import jakarta.ws.rs.SeBootstrap;
import jakarta.ws.rs.core.*;
import jakarta.ws.rs.ext.RuntimeDelegate;
import java.util.concurrent.CompletionStage;

public class RestDelegateProbe {
    public static final class App extends Application {}
    public static final class Delegate extends RuntimeDelegate {
        public UriBuilder createUriBuilder() { throw new AssertionError(); }
        public Response.ResponseBuilder createResponseBuilder() { throw new AssertionError(); }
        public Variant.VariantListBuilder createVariantListBuilder() { throw new AssertionError(); }
        public Link.Builder createLinkBuilder() { throw new AssertionError(); }
        public <T> T createEndpoint(Application app, Class<T> type) { throw new AssertionError(); }
        public <T> HeaderDelegate<T> createHeaderDelegate(Class<T> type) { throw new AssertionError(); }
        public SeBootstrap.Configuration.Builder createConfigurationBuilder() {
            System.out.println("configuration");
            return null;
        }
        public EntityPart.Builder createEntityPartBuilder(String name) {
            System.out.println("part " + name);
            return null;
        }
        public CompletionStage<SeBootstrap.Instance> bootstrap(Application app, SeBootstrap.Configuration config) {
            System.out.println(app.getClasses().isEmpty() + ":" + app.getProperties().isEmpty());
            return null;
        }
        public CompletionStage<SeBootstrap.Instance> bootstrap(Class<? extends Application> app, SeBootstrap.Configuration config) {
            System.out.println(app == App.class);
            return null;
        }
    }

    public static void main(String[] args) {
        RuntimeDelegate delegate = new Delegate();
        RuntimeDelegate.setInstance(delegate);
        try {
            System.out.println(RuntimeDelegate.getInstance() == delegate);
            System.out.println(Link.Builder.class.isInterface());
            System.out.println(Response.StatusType.class.isInterface());
            RuntimeDelegate.HeaderDelegate<String> formatter = new RuntimeDelegate.HeaderDelegate<>() {
                public String fromString(String text) { return text.trim(); }
                public String toString(String value) { return "<" + value + ">"; }
            };
            System.out.println(formatter.toString(formatter.fromString("  test  ")));
            System.out.println(new Application().getSingletons().isEmpty());
            SeBootstrap.Configuration.builder();
            EntityPart.withName("demo");
            SeBootstrap.start(new App(), null);
            SeBootstrap.start(App.class, null);
        } finally {
            RuntimeDelegate.setInstance(null);
        }
    }
}
