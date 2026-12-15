import java.net.MalformedURLException;
import javax.management.remote.JMXServiceURL;

public class JmxServiceURLProbe {
    static void print(JMXServiceURL u) {
        System.out.println(u + "|" + u.getProtocol() + "|" + u.getHost() + "|" + u.getPort()
                + "|" + u.getURLPath() + "|" + u.hashCode() + "|" + (u.toString() == u.toString()));
    }

    static void error(MalformedURLException e) {
        System.out.println(e.getMessage() + "|" + (e.getCause() instanceof java.net.UnknownHostException));
    }

    public static void main(String[] args) throws Exception {
        for (String s : new String[]{
            "service:jmx:rmi:///jndi/rmi://localhost:1099/jmxrmi", "SERVICE:JMX:RMI://Server:0009;foo=bar",
            "service:jmx:foo+bar-1://127.0.0.1:65536/path?key=value", "service:jmx:rmi://host:0",
            "service:jmx:rmi://[::1]:42/path", "service:jmx:rmi://[2001:db8::1%3]",
            "service:jmx:rmi://", "service:jmx:rmi://123", "service:jmx:rmi://[::ffff:127.0.0.1]",
            "", "http://host", "service:jmx:no-colon", "service:jmx:abc.def://host", "service:jmx:0://",
            "service:jmx:rmi://:42", "service:jmx:rmi://host:-1", "service:jmx:rmi://host:2147483648",
            "service:jmx:rmi://host_name", "service:jmx:rmi://host..name", "service:jmx:rmi://host.2",
            "service:jmx:rmi://256.1.2.3", "service:jmx:rmi://a-","service:jmx:rmi://[::1",
            "service:jmx:rmi://[host]", "service:jmx:rmi://[::bad::]", "service:jmx:rmi://h/あ",
            "service:jmx:rmi://host/\n"}) {
            try { print(new JMXServiceURL(s)); } catch (MalformedURLException e) { error(e); }
        }
        for (String h : new String[]{"host", "", "::1", "[::1]", "[abc]", "[[::1]]", "[::1", "a_b", "1.2.3.004"}) {
            try { print(new JMXServiceURL(null, h, 0, "/日本語")); } catch (MalformedURLException e) { error(e); }
        }
        try { new JMXServiceURL("rmi", "host", -1); } catch (MalformedURLException e) { error(e); }
        try { new JMXServiceURL("rmi", "", 0, "bad"); } catch (MalformedURLException e) { error(e); }
        try { new JMXServiceURL(null); } catch (NullPointerException e) { System.out.println("null"); }
        JMXServiceURL local = new JMXServiceURL(null, null, 9999);
        System.out.println(local.getProtocol() + "/" + local.getHost().isEmpty() + "/" + local.getPort());
        JMXServiceURL a = new JMXServiceURL("RMI", "Host", 12);
        print(a);
        System.out.println(a.equals(new JMXServiceURL("rmi", "HOST", 12, null)));
        System.out.println(a.equals(new JMXServiceURL("rmi", "host", 12, "/")));
        System.out.println(a.equals(new JMXServiceURL("rmi", "host", 13)));
        System.out.println(a.equals(null) + "/" + a.equals("string"));
        System.out.println(JMXServiceURL.class.getConstructor(String.class).getExceptionTypes()[0] == MalformedURLException.class);
    }
}
