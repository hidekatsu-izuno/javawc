import jakarta.ws.rs.SeBootstrap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;

public class RestShutdownProbe implements SeBootstrap.Instance {
    public SeBootstrap.Configuration configuration() { return null; }
    public <T> T unwrap(Class<T> type) { return type.cast(this); }
    public CompletionStage<StopResult> stop() {
        System.out.println("stop");
        return CompletableFuture.completedFuture(null);
    }
    public static void main(String[] args) {
        new RestShutdownProbe().stopOnShutdown(result -> System.out.println("stopped"));
        System.out.println("registered");
    }
}
