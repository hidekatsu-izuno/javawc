import java.io.IOException;
import java.net.MalformedURLException;
import java.util.*;
import javax.management.remote.*;
import mock.test_protocol.ClientProvider;
import static javax.management.remote.JMXConnectorFactory.*;

public class JmxConnectorFactoryProbe {
    public static class First implements JMXConnectorProvider {
        public JMXConnector newJMXConnector(JMXServiceURL url, Map<String, ?> env) throws IOException {
            String protocol = url.getProtocol();
            if (protocol.equals("broken")) throw new IOException("broken");
            if (protocol.equals("stop")) throw new JMXProviderException("stop");
            if (protocol.equals("recover")) throw new IOException("retry");
            throw new MalformedURLException("skip");
        }
    }

    public static class Second extends ClientProvider {
        public JMXConnector newJMXConnector(JMXServiceURL url, Map<String, ?> env) {
            if (url.getProtocol().equals("unknown") || url.getProtocol().equals("broken")) return null;
            if (env == input) throw new AssertionError("expected a copy");
            id = "service";
            return this;
        }
    }

    static JMXServiceURL url(String protocol) throws IOException {
        return new JMXServiceURL("service:jmx:" + protocol + "://localhost");
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static void failure(String protocol, Object key, Object value) throws Exception {
        Map env = new HashMap();
        if (key != null) env.put(key, value);
        try {
            newJMXConnector(url(protocol), env);
            throw new AssertionError(protocol);
        } catch (IOException | IllegalArgumentException e) {
            System.out.println(e + " / " + e.getCause());
        }
    }

    public static void main(String[] args) throws Exception {
        JMXServiceURL url = url("test-protocol");
        Map<String, Object> env = new HashMap<>();
        ClientProvider.input = env;
        env.put(PROTOCOL_PROVIDER_PACKAGES, "absent|mock");
        System.out.println(newJMXConnector(url, env).getConnectionId());
        System.out.println(connect(url, env).getConnectionId());
        System.out.println(env.size());
        ClassLoader child = new ClassLoader(JmxConnectorFactoryProbe.class.getClassLoader()) {};
        env.put(PROTOCOL_PROVIDER_CLASS_LOADER, child);
        System.out.println(connect(url, env).getConnectionId());
        System.out.println(env.get(PROTOCOL_PROVIDER_CLASS_LOADER) == child);
        ClientProvider.input = null;
        System.setProperty(PROTOCOL_PROVIDER_PACKAGES, "mock");
        try {
            System.out.println(connect(url).getConnectionId());
        } finally {
            System.clearProperty(PROTOCOL_PROVIDER_PACKAGES);
        }
        System.out.println(connect(url).getConnectionId());
        System.out.println(connect(url("recover")).getConnectionId());
        failure("unknown", null, null);
        failure("broken", null, null);
        failure("stop", null, null);
        failure("test-protocol", PROTOCOL_PROVIDER_PACKAGES, "wrong|mock");
        failure("test-protocol", PROTOCOL_PROVIDER_PACKAGES, "broken|mock");
        failure("x", PROTOCOL_PROVIDER_PACKAGES, "x||y");
        failure("x", PROTOCOL_PROVIDER_PACKAGES, 7);
        failure("x", PROTOCOL_PROVIDER_CLASS_LOADER, "wrong");
        failure("x", 17, true);
        try {
            newJMXConnector(null, null);
        } catch (NullPointerException e) {
            System.out.println(e);
        }
        try {
            connect(null);
        } catch (NullPointerException e) {
            System.out.println(e);
        }
    }
}
