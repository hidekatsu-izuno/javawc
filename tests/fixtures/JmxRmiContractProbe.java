import javax.management.remote.JMXServiceURL;
import javax.management.remote.rmi.*;
import java.rmi.Remote;

public class JmxRmiContractProbe {
    static class Server implements RMIServer {
        public String getVersion() { return "local"; }
        public RMIConnection newClient(Object credentials) { return null; }
    }
    public static void main(String[] args) throws Exception {
        RMIServer server = new Server();
        System.out.println(server.getVersion() + "/" + server.newClient(null));
        System.out.println(Remote.class.isAssignableFrom(RMIConnection.class));
        JMXServiceURL url = new JMXServiceURL("service:jmx:rmi://localhost:9999");
        System.out.println(new RMIConnector(url, null).getAddress() == url);
        System.out.println(new RMIConnector(server, null).getAddress());
        try { new RMIConnector((RMIServer) null, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
