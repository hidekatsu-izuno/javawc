import example.Api;
import jakarta.ws.rs.Path;
import java.net.URI;
import org.glassfish.jersey.jdkhttp.JdkHttpServerFactory;
import org.glassfish.jersey.server.ResourceConfig;

public class Reference {
    public static void main(String[] args) throws ClassNotFoundException {
        Class<?> resource = Class.forName(args[0]);
        ResourceConfig config = ResourceConfig.forApplication(new Api()).register(resource);
        for (Class<?> nested : resource.getDeclaredClasses()) {
            if (nested.isAnnotationPresent(Path.class)) config.register(nested);
        }
        var server = JdkHttpServerFactory.createHttpServer(URI.create("http://127.0.0.1:0/"), config);
        System.out.println("Serving HTTP on http://127.0.0.1:" + server.getAddress().getPort() + "/");
    }
}
