import java.io.*;
import java.rmi.server.RMIClientSocketFactory;
import java.util.Base64;
import javax.rmi.ssl.SslRMIClientSocketFactory;

public final class SslRmiWireProbe {
    public static void main(String[] args) throws Exception {
        RMIClientSocketFactory factory = new SslRMIClientSocketFactory();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(factory);
            out.writeObject(factory);
        }
        if (args.length > 0 && args[0].equals("write")) {
            System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
            return;
        }
        byte[] data = args.length == 0 ? bytes.toByteArray() : Base64.getDecoder().decode(args[0]);
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(data))) {
            RMIClientSocketFactory copy = (RMIClientSocketFactory) in.readObject();
            System.out.println(copy.equals(factory) + "/" + (copy.hashCode() == factory.hashCode())
                    + "/" + (copy == in.readObject()));
        }
    }
}
