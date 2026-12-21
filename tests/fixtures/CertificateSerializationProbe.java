import java.io.*;
import java.security.cert.*;
import java.util.Collections;

public class CertificateSerializationProbe {
    static class CertProxy extends CertificateValueProbe.Value {
        CertProxy(byte[] bytes) { super("X.509", bytes); }
        Object replace() throws ObjectStreamException { return writeReplace(); }
        static class Rep extends CertificateRep {
            Rep(byte[] data) { super("X.509", data); }
            Object resolve() throws ObjectStreamException { return readResolve(); }
        }
    }
    static abstract class PathProxy extends CertPath {
        PathProxy() { super("X.509"); }
        static class Rep extends CertPathRep {
            Rep(byte[] data) { super("X.509", data); }
            Object resolve() throws ObjectStreamException { return readResolve(); }
        }
    }
    static Object roundTrip(Object value) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(value);
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            return in.readObject();
        }
    }
    public static void main(String[] args) throws Exception {
        CertificateFactory factory = CertificateFactory.getInstance("X.509");
        Certificate cert = factory.generateCertificate(CertificateSerializationProbe.class.getResourceAsStream("/actual.cer"));
        CertPath path = factory.generateCertPath(Collections.singletonList(cert));
        System.out.println(new CertProxy(cert.getEncoded()).replace().getClass().getName());
        System.out.println(cert.equals(new CertProxy.Rep(cert.getEncoded()).resolve()));
        System.out.println(path.equals(new PathProxy.Rep(path.getEncoded()).resolve()));
        try {
            new CertProxy(null).replace();
            throw new AssertionError();
        } catch (NotSerializableException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            new PathProxy.Rep(new byte[]{1,2,3}).resolve();
            throw new AssertionError();
        } catch (NotSerializableException expected) {
            System.out.println(expected.getCause() instanceof CertificateException);
        }
        System.out.println(cert.equals(roundTrip(cert)));
        System.out.println(path.equals(roundTrip(path)));
    }
}
