import java.io.*;
import java.util.Base64;
import javax.management.remote.JMXPrincipal;

// Reference JVM only. The public constructor disallows a null principal name.
public class JmxNullPrincipalStream {
    public static void main(String[] args) throws IOException {
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buffer) {
            { enableReplaceObject(true); }
            protected Object replaceObject(Object value) {
                return "omit".equals(value) ? null : value;
            }
        }) {
            out.writeObject(new JMXPrincipal("omit"));
        }
        System.out.println(Base64.getEncoder().encodeToString(buffer.toByteArray()));
    }
}
