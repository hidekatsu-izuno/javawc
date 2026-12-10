import java.io.ByteArrayInputStream;
import java.security.cert.CertPath;
import java.security.cert.CertificateFactory;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;

public class CertificateFactoryPathProbe {
    public static void main(String[] args) throws Exception {
        CertificateFactory factory = CertificateFactory.getInstance("x509");
        CertificateFactory named = CertificateFactory.getInstance("X.509", "SUN");
        System.out.println(factory.getType() + "/" + factory.getProvider().getName()
                + "/" + (factory.getProvider() == named.getProvider()));

        byte[] empty = {0x30, 0};
        ByteArrayInputStream input = new ByteArrayInputStream(new byte[]{0x30, 0, 0x30, 0, 55});
        CertPath first = factory.generateCertPath(input);
        System.out.println(first.getType() + "/" + first.getCertificates().size()
                + "/" + Arrays.equals(empty, first.getEncoded()) + "/" + input.available());
        CertPath second = named.generateCertPath(input, "PkiPath");
        System.out.println(first.equals(second) + "/" + (first.hashCode() == second.hashCode())
                + "/" + input.read());

        CertPath list = factory.generateCertPath(Collections.emptyList());
        System.out.println(list.equals(second));
        Iterator<String> encodings = named.getCertPathEncodings();
        System.out.println(encodings.next() + "/" + encodings.next() + "/" + encodings.hasNext());
    }
}
