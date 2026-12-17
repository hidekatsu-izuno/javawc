import jakarta.websocket.EndpointConfig;
import jakarta.websocket.Extension;
import jakarta.websocket.WebSocketContainer;
import jakarta.websocket.server.HandshakeRequest;
import jakarta.websocket.server.ServerContainer;
import jakarta.websocket.server.ServerEndpoint;
import jakarta.websocket.server.ServerEndpointConfig;
import jakarta.websocket.server.ServerEndpointConfig.Builder;
import jakarta.websocket.server.ServerEndpointConfig.Configurator;
import java.util.List;

@ServerEndpoint(value = "/rooms/{room}", subprotocols = {"a", "b"})
public class WebSocketServerProbe {
    private static final class Ext implements Extension {
        private final String name;
        Ext(String name) { this.name = name; }
        public String getName() { return name; }
        public List<Parameter> getParameters() { return List.of(); }
    }

    private static void provider(String alias) throws Exception {
        if (Class.forName(alias) != ServerEndpointConfig.class) throw new AssertionError();
        Configurator policy = Builder.create(WebSocketServerProbe.class, "/room").build().getConfigurator();
        if (!policy.checkOrigin("https://example.org")) throw new AssertionError();
        if (!"b".equals(policy.getNegotiatedSubprotocol(List.of("a", "b"), List.of("x", "b", "a"))))
            throw new AssertionError();
        if (!"".equals(policy.getNegotiatedSubprotocol(List.of("a"), List.of("b"))))
            throw new AssertionError();
        Extension wanted = new Ext("wanted");
        List<Extension> negotiated = policy.getNegotiatedExtensions(
            List.of(new Ext("wanted")), List.of(new Ext("unknown"), wanted));
        if (negotiated.size() != 1 || negotiated.get(0) != wanted) throw new AssertionError();
        if (policy.getEndpointInstance(WebSocketServerProbe.class) == null) throw new AssertionError();
        System.out.println("OK");
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            provider(args[0]);
            return;
        }
        ServerEndpoint annotation = WebSocketServerProbe.class.getAnnotation(ServerEndpoint.class);
        System.out.println(annotation.value());
        System.out.println(annotation.subprotocols()[1]);
        System.out.println(annotation.configurator() == Configurator.class);
        System.out.println(annotation.encoders().length);
        System.out.println(HandshakeRequest.class.getField("SEC_WEBSOCKET_KEY").get(null));
        System.out.println(WebSocketContainer.class.isAssignableFrom(ServerContainer.class));
        System.out.println(EndpointConfig.class.isAssignableFrom(ServerEndpointConfig.class));
        Configurator custom = new Configurator();
        Builder builder = Builder.create(WebSocketServerProbe.class, "/room")
            .encoders(null).decoders(null).extensions(null)
            .subprotocols(List.of("a", "b")).configurator(custom);
        ServerEndpointConfig config = builder.build();
        System.out.println(config.getEndpointClass() == WebSocketServerProbe.class);
        System.out.println(config.getPath());
        System.out.println(config.getConfigurator() == custom);
        System.out.println(config.getSubprotocols().get(1));
        System.out.println(config.getEncoders().size() + config.getDecoders().size() + config.getExtensions().size());
        config.getUserProperties().put("key", "value");
        System.out.println(config.getUserProperties().get("key"));
        System.out.println(builder.build().getUserProperties().isEmpty());
        try {
            config.getSubprotocols().add("c");
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("read only");
        }
        try {
            Builder.create(null, "/room");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("missing endpoint");
        }
        try {
            Builder.create(WebSocketServerProbe.class, "room");
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("bad path");
        }
    }
}
