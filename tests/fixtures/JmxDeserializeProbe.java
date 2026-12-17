import java.io.ObjectInputStream;
import javax.management.*;

@SuppressWarnings({"deprecation", "removal"})
public class JmxDeserializeProbe {
    // ObjectOutputStream header and one block containing an int and a boolean.
    static final byte[] DATA = {(byte)0xac, (byte)0xed, 0, 5, 0x77, 5, 0x12, 0x34, 0x56, 0x78, 1};
    static void read(ObjectInputStream input) throws Exception {
        try (input) {
            System.out.println(input.readInt() + "/" + input.readBoolean());
        }
    }
    public static void main(String[] args) throws Exception {
        MBeanServer server = MBeanServerFactory.newMBeanServer();
        ObjectName delegate = MBeanServerDelegate.DELEGATE_NAME;
        ObjectName loader = new ObjectName("test:type=Loader");
        ObjectName absent = new ObjectName("test:type=Missing");
        server.registerMBean(new JmxLoadingProbe.Loader(), loader);
        read(server.deserialize(delegate, DATA));
        read(server.deserialize("java.lang.String", DATA));
        read(server.deserialize("java.lang.String", null, DATA));
        read(server.deserialize("JmxLoadingProbe$Target", loader, DATA));
        System.out.println(JmxLoadingProbe.initialized);
        try { server.deserialize(absent, new byte[0]); }
        catch (InstanceNotFoundException expected) { System.out.println("missing bean"); }
        try { server.deserialize(delegate, new byte[] {0, 0, 0, 0}); }
        catch (OperationsException expected) { System.out.println(expected.getMessage()); }
        try { server.deserialize("java.lang.String", new byte[] {1}); }
        catch (OperationsException expected) { System.out.println(expected.getMessage()); }
        try { server.deserialize("missing.Type", new byte[0]); }
        catch (ReflectionException expected) {
            System.out.println(expected.getTargetException() instanceof ClassNotFoundException);
            System.out.println(expected.getMessage());
        }
        try { server.deserialize("java.lang.String", absent, DATA); }
        catch (ReflectionException expected) { System.out.println(expected.getMessage()); }
        try { server.deserialize("missing.Type", absent, new byte[0]); }
        catch (RuntimeOperationsException expected) { System.out.println(expected.getMessage()); }
        try { server.deserialize((String)null, DATA); }
        catch (RuntimeOperationsException expected) { System.out.println(expected.getMessage()); }
        try { server.deserialize(delegate, null); }
        catch (RuntimeOperationsException expected) {
            System.out.println(expected.getTargetException() instanceof IllegalArgumentException);
            System.out.println(expected.getMessage());
        }
    }
}
