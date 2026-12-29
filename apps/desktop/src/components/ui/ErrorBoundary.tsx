import { Component, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  public override state: ErrorBoundaryState = {
    hasError: false,
    errorMessage: "",
  };

  public static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      errorMessage: error.message || "Unexpected rendering failure",
    };
  }

  public override componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error("ARPCODE UI ErrorBoundary caught error:", error.message, info.componentStack);
  }

  public override render(): ReactNode {
    if (this.state.hasError) {
      return (
        <main className="arp-shell">
          <section className="arp-card" role="alert">
            <h1 className="arp-card-title">ARPCODE encountered an unexpected UI error</h1>
            <p className="arp-error-banner">{this.state.errorMessage}</p>
          </section>
        </main>
      );
    }

    return this.props.children;
  }
}
