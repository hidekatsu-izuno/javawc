import java.nio.file.Path;
import org.apache.catalina.Context;
import org.apache.catalina.startup.Tomcat;

public final class ServletReferenceServer {
    public static void main(String[] args) throws Exception {
        Tomcat server = new Tomcat();
        server.setBaseDir(Path.of(args[0]).toAbsolutePath().toString());
        server.setPort(0);
        server.getConnector().setProperty("address", "127.0.0.1");
        boolean listeners = args.length > 2 && args[2].equals("--listeners");
        if (listeners || (args.length > 2 && args[2].equals("--lifecycle"))) {
            server.enableNaming();
        }
        Context root = server.addWebapp("", Path.of(args[1]).toAbsolutePath().toString());
        if (args.length > 2 && args[2].equals("--declare-roles")) {
            for (String role : new String[] {"reader", "writer", "after", "base", "**", "annotated", "listener"}) {
                String user = role.equals("**") ? "stars" : role;
                server.addUser(user, "fixture");
                server.addRole(user, role);
            }
        }
        server.start();
        if (!root.getState().isAvailable() || server.getConnector().getLocalPort() <= 0) {
            server.stop();
            throw new IllegalStateException("WAR did not start");
        }
        System.out.println("Serving HTTP on http://127.0.0.1:" + server.getConnector().getLocalPort() + "/");
        if (listeners) {
            Runtime.getRuntime().addShutdownHook(new Thread(() -> {
                try {
                    server.stop();
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }));
        }
        server.getServer().await();
    }
}
