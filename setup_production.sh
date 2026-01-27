#!/usr/bin/env bash
set -euo pipefail

# =========================
# CONFIG
# =========================
DOMAIN="${DOMAIN:-rps-linera.xyz}"
EMAIL="${EMAIL:-egor4042007@gmail.com}"
WORK_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CLIENT_DIR="$WORK_DIR/source_code/client"
RUN_USER="${SUDO_USER:-$(whoami)}"
BUILD_DIR="$CLIENT_DIR/build"

echo ">>> Starting deployment for $DOMAIN..."

# =========================
# INSTALL SYSTEM PACKAGES
# =========================
echo ">>> Installing system packages..."
sudo apt-get update -y
sudo apt-get install -y ca-certificates curl gnupg ufw nginx certbot python3-certbot-nginx openssl

# Install Node.js 20.x
if ! command -v node &> /dev/null; then
    curl -fsSL https://deb.nodesource.com/setup_20.x | sudo -E bash -
    sudo apt-get install -y nodejs
fi

# =========================
# UFW FIREWALL
# =========================
echo ">>> Configuring Firewall..."
sudo ufw allow OpenSSH
sudo ufw allow "Nginx Full"
sudo ufw --force enable

# =========================
# ENVIRONMENT CONFIG
# =========================
echo ">>> Generating .env file..."
DEFAULT_LINERA_APP_ID="$(grep -E '^REACT_APP_LINERA_APPLICATION_ID=' "$CLIENT_DIR/.env" 2>/dev/null | head -n 1 | cut -d= -f2- || true)"
DEFAULT_LINERA_APP_ID="${DEFAULT_LINERA_APP_ID:-96b40cdd47f1695ed193e63a0f513db2e636b18e1026203855ff9094cfbab271}"
LINERA_APP_ID="${LINERA_APP_ID:-$DEFAULT_LINERA_APP_ID}"
LINERA_FAUCET_URL="${LINERA_FAUCET_URL:-https://faucet.testnet-conway.linera.net}"
LINERA_MATCHMAKER_CHAIN_ID="${LINERA_MATCHMAKER_CHAIN_ID:-45c6ea1ec5975879c206f4fe7e427a11f21cf75a9e281623bcb43ba1865c8b2c}"
LEADERBOARD_CHAIN_ID="${LEADERBOARD_CHAIN_ID:-9791946ff0875b01a546bd10e0e7ba152862ebbcf8dc955e9c4f9d349c6bf9ac}"

if [ -z "${LINERA_APP_ID}" ]; then
    echo "Missing LINERA_APP_ID (or REACT_APP_LINERA_APPLICATION_ID in source_code/client/.env)"
    exit 1
fi

cat > "$CLIENT_DIR/.env" <<EOF
REACT_APP_LINERA_APPLICATION_ID=$LINERA_APP_ID
REACT_APP_LINERA_FAUCET_URL=$LINERA_FAUCET_URL
REACT_APP_LINERA_MATCHMAKER_CHAIN_ID=$LINERA_MATCHMAKER_CHAIN_ID
REACT_APP_LEADERBOARD_CHAIN_ID=$LEADERBOARD_CHAIN_ID
REACT_APP_LEADERBOARD_API_URL=
EOF

# =========================
# BUILD FRONTEND
# =========================
echo ">>> Building frontend..."
cd "$CLIENT_DIR"
if [ ! -d "node_modules" ]; then
    npm ci
fi
npm run build

# Deploy Frontend Files
sudo mkdir -p /var/www/$DOMAIN
sudo rm -rf /var/www/$DOMAIN/*
sudo cp -r "$BUILD_DIR/"* /var/www/$DOMAIN/
sudo chown -R www-data:www-data /var/www/$DOMAIN

# =========================
# NGINX CONFIG
# =========================
echo ">>> Configuring Nginx..."

# Ensure dummy certs exist if we are running for the first time
# This allows Nginx to start so Certbot can run its tests.
if [ ! -f "/etc/letsencrypt/live/$DOMAIN/fullchain.pem" ]; then
    echo ">>> Creating temporary certificates..."
    sudo mkdir -p /etc/letsencrypt/live/$DOMAIN
    sudo openssl req -x509 -nodes -days 365 -newkey rsa:2048 \
        -keyout /etc/letsencrypt/live/$DOMAIN/privkey.pem \
        -out /etc/letsencrypt/live/$DOMAIN/fullchain.pem \
        -subj "/CN=$DOMAIN"
    
    if [ ! -f "/etc/letsencrypt/ssl-dhparams.pem" ]; then
        sudo openssl dhparam -out /etc/letsencrypt/ssl-dhparams.pem 2048
    fi
    
    if [ ! -f "/etc/letsencrypt/options-ssl-nginx.conf" ]; then
        sudo bash -c "cat > /etc/letsencrypt/options-ssl-nginx.conf <<'ENFOF'
ssl_session_cache shared:le_nginx_SSL:10m;
ssl_session_timeout 1440m;
ssl_session_tickets off;
ssl_protocols TLSv1.2 TLSv1.3;
ssl_prefer_server_ciphers off;
ssl_ciphers \"ECDHE-ECDSA-AES128-GCM-SHA256:ECDHE-RSA-AES128-GCM-SHA256:ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384:ECDHE-ECDSA-CHACHA20-POLY1305:ECDHE-RSA-CHACHA20-POLY1305:DHE-RSA-AES128-GCM-SHA256:DHE-RSA-AES256-GCM-SHA384\";
ENFOF"
    fi
fi

# Link site
sudo rm -f /etc/nginx/sites-enabled/default

# Generate Initial Nginx Config (will be overwritten after certbot)
cat <<EOF | sudo tee /etc/nginx/sites-available/$DOMAIN > /dev/null
server {
    listen 80;
    server_name $DOMAIN www.$DOMAIN;
    return 301 https://\$server_name\$request_uri;
}

server {
    listen 443 ssl http2;
    server_name $DOMAIN www.$DOMAIN;

    ssl_certificate /etc/letsencrypt/live/$DOMAIN/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/$DOMAIN/privkey.pem;
    include /etc/letsencrypt/options-ssl-nginx.conf;
    ssl_dhparam /etc/letsencrypt/ssl-dhparams.pem;

    root /var/www/$DOMAIN;
    index index.html;
}
EOF

sudo ln -sf /etc/nginx/sites-available/$DOMAIN /etc/nginx/sites-enabled/$DOMAIN
sudo nginx -t
sudo systemctl restart nginx

# =========================
# SSL CERTIFICATES
# =========================
echo ">>> Running Certbot..."
sudo certbot --nginx --non-interactive --agree-tos --expand --cert-name "$DOMAIN" -m "$EMAIL" -d "$DOMAIN" -d "www.$DOMAIN" --redirect

# =========================
# FIX SSL CONFIGURATION
# =========================
echo ">>> Applying final Nginx configuration..."

cat <<EOF | sudo tee /etc/nginx/sites-available/$DOMAIN > /dev/null
# Map Upgrade header to Connection header for SSE/WebSocket support
map \$http_upgrade \$connection_upgrade {
    default upgrade;
    ''      keep-alive;
}

server {
    listen 80;
    server_name $DOMAIN www.$DOMAIN;
    return 301 https://\$server_name\$request_uri;
}

server {
    listen 443 ssl http2;
    server_name $DOMAIN www.$DOMAIN;

    ssl_certificate /etc/letsencrypt/live/$DOMAIN/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/$DOMAIN/privkey.pem;
    include /etc/letsencrypt/options-ssl-nginx.conf;
    ssl_dhparam /etc/letsencrypt/ssl-dhparams.pem;

    root /var/www/$DOMAIN;
    index index.html;

    # =============================================================
    # GLOBAL HEADERS (Applied to everything served by this block)
    # =============================================================
    
    # 1. Enable SharedArrayBuffer (WASM threads)
    add_header Cross-Origin-Opener-Policy "same-origin" always;
    add_header Cross-Origin-Embedder-Policy "require-corp" always;
    add_header Cross-Origin-Resource-Policy "same-origin" always;

    # 2. Allow 'eval' for WASM/JS bindings (Fixes CSP error)
    # We allow 'self', https:, data:, blob:, and 'unsafe-eval'/'unsafe-inline'
    add_header Content-Security-Policy "default-src 'self' https: data: blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; connect-src 'self' https: wss:; object-src 'none'; base-uri 'self';" always;

    location /static/ {
        root /var/www/$DOMAIN;
        add_header Cross-Origin-Opener-Policy "same-origin" always;
        add_header Cross-Origin-Embedder-Policy "require-corp" always;
        add_header Cross-Origin-Resource-Policy "same-origin" always;
        add_header Cache-Control "public, max-age=31536000, immutable";
    }

    # Leaderboard API proxy
    location /api/leaderboard {
        proxy_pass http://127.0.0.1:5055;
        proxy_http_version 1.1;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
        proxy_read_timeout 60s;
        proxy_connect_timeout 60s;
    }

    # Static files
    location / {
        try_files \$uri /index.html;
    }
}
EOF

sudo nginx -t
sudo systemctl reload nginx

echo "====================================="
echo " Deployment completed successfully!  "
echo " Frontend: https://$DOMAIN/"
echo "====================================="
