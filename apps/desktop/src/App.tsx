import { useEffect, useState } from "react";
import { ErrorBoundary } from "./components/ui";
import { FoundationDiagnosticsModal } from "./features/diagnostics/FoundationDiagnosticsModal";
import { HomeScreen } from "./features/home/HomeScreen";

export function App() {
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "d") {
        event.preventDefault();
        setDiagnosticsOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <ErrorBoundary>
      <HomeScreen />
      <FoundationDiagnosticsModal
        open={diagnosticsOpen}
        onClose={() => setDiagnosticsOpen(false)}
      />
    </ErrorBoundary>
  );
}

export default App;
