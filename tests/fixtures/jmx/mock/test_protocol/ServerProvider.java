package mock.test_protocol;

import java.io.IOException;
import java.util.Map;
import javax.management.MBeanServer;
import javax.management.remote.*;

public class ServerProvider implements JMXConnectorServerProvider {
    public JMXConnectorServer newJMXConnectorServer(JMXServiceURL url, Map<String, ?> env,
                                                     MBeanServer server) throws IOException {
        try {
            env.clear();
            throw new AssertionError("expected read-only environment");
        } catch (UnsupportedOperationException expected) {
            return new Local(server, url, env);
        }
    }

    public static class Local extends JMXConnectorServer {
        private JMXServiceURL url;
        private Map<String, ?> attributes;
        private boolean active;
        public Local() {}
        public Local(MBeanServer server, JMXServiceURL url, Map<String, ?> env) {
            super(server);
            this.url = url;
            attributes = env;
        }
        public void start() { active = true; }
        public void stop() { active = false; }
        public boolean isActive() { return active; }
        public JMXServiceURL getAddress() { return url; }
        public Map<String, ?> getAttributes() { return attributes; }
        public void open(String id) { connectionOpened(id, "hello", "data"); }
        public void close(String id) { connectionClosed(id, "bye", null); }
        public void fail(String id) { connectionFailed(id, "failed", null); }
    }
}
