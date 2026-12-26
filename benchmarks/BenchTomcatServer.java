import java.nio.file.Path;
import org.apache.catalina.Context;
import org.apache.catalina.startup.Tomcat;

public final class BenchTomcatServer {
    public static void main(String[] args) throws Exception {
        if (args.length < 2) {
            System.err.println("usage: BenchTomcatServer <baseDir> <warPath> [port]");
            System.exit(2);
        }
        Tomcat server = new Tomcat();
        server.setBaseDir(Path.of(args[0]).toAbsolutePath().toString());
        int port = args.length >= 3 ? Integer.parseInt(args[2]) : 0;
        server.setPort(port);
        var connector = server.getConnector();
        connector.setProperty("address", "127.0.0.1");
        // Allow unlimited keep-alive requests per connection for fair comparison with hyper.
        connector.setProperty("maxKeepAliveRequests", "-1");
        connector.setProperty("tcpNoDelay", "true");
        Context root = server.addWebapp("", Path.of(args[1]).toAbsolutePath().toString());
        server.start();
        if (!root.getState().isAvailable() || connector.getLocalPort() <= 0) {
            server.stop();
            throw new IllegalStateException("WAR did not start");
        }
        System.out.println("Serving HTTP on http://127.0.0.1:" + connector.getLocalPort() + "/");
        System.out.flush();
        server.getServer().await();
    }
}
