import java.net.InetAddress;
import java.lang.management.ManagementFactory;
import javax.management.*;
import javax.security.auth.Subject;
import org.javawc.management.RemoteJmxServer;

public class OptionalJmxServer {
    public interface SampleMBean { int getCount(); boolean isEnabled(); }
    public static class Sample implements SampleMBean {
        public boolean isEnabled() { return true; }
        public int getCount() { return 37; }
    }
    public static void main(String[] args) throws Exception {
        MBeanServer beans = ManagementFactory.getPlatformMBeanServer();
        beans.registerMBean(new Sample(), new ObjectName("app:type=Sample"));
        try (RemoteJmxServer server = new RemoteJmxServer(InetAddress.getByName("127.0.0.1"), 0,
                beans, credentials -> {
                    if (!(credentials instanceof String[])) throw new SecurityException("missing");
                    String[] pair = (String[])credentials;
                    if (pair.length != 2 || !"probe".equals(pair[0]) || !"test".equals(pair[1]))
                        throw new SecurityException("invalid");
                    return new Subject();
                }, args.length == 0 ? null : SslRmiHandshakeProbe.context("server", false))) {
            System.out.println(server.getPort());
            System.out.flush();
            server.serve();
        }
    }
}
