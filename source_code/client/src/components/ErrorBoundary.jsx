import React from "react";

class ErrorBoundary extends React.Component {
    constructor(props) {
        super(props);
        this.state = { hasError: false };
    }

    static getDerivedStateFromError(error) {
        return { hasError: true };
    }

    componentDidCatch(error, errorInfo) {
        console.error("ErrorBoundary caught an error", error, errorInfo);
    }

    render() {
        if (this.state.hasError) {
            return this.props.children; // Continue rendering children even after error? 
            // Or maybe render nothing or a fallback. 
            // The user wants "not react", so maybe just ignore it if possible, 
            // or show a toast. But strictly ignoring might leave broken UI.
            // Let's render children and hope for the best, or purely return null if it's critical.
            // Actually, returning children might cause infinite loop if render fails.
            // Let's return a fallback UI that looks normal or just a simple error message in a banner.

            // However, usually "red screen" is "Uncaught Error". If we catch it, red screen goes away.
            return (
                <div style={{ padding: 20, color: "white", textAlign: "center" }}>
                    <h3>Something went wrong. Please refresh.</h3>
                </div>
            );
        }

        return this.props.children;
    }
}

export default ErrorBoundary;
