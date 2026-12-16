import example.Api;
import example.Books;
import java.net.URI;
import org.glassfish.jersey.jdkhttp.JdkHttpServerFactory;
import org.glassfish.jersey.server.ResourceConfig;

public class Reference {
    public static void main(String[] args) {
        ResourceConfig config = ResourceConfig.forApplication(new Api()).register(Books.class);
        var server = JdkHttpServerFactory.createHttpServer(URI.create("http://127.0.0.1:0/"), config);
        System.out.println("Serving HTTP on http://127.0.0.1:" + server.getAddress().getPort() + "/");
    }
}
