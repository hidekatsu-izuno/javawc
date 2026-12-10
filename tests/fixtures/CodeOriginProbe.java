import java.io.InputStream;
import java.security.CodeSigner;
import java.security.CodeSource;
import java.security.ProtectionDomain;
import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.util.Arrays;

public final class CodeOriginProbe {
    static final class Peer {}
    public static void main(String[] args) throws Exception {
        Class<?> type = CodeOriginProbe.class;
        ProtectionDomain domain = type.getProtectionDomain();
        CodeSource source = domain.getCodeSource();
        Certificate[] certs = source.getCertificates();
        CodeSigner[] signers = source.getCodeSigners();
        Object[] classSigners = type.getSigners();
        System.out.println("location=" + source.getLocation().equals(Peer.class.getProtectionDomain().getCodeSource().getLocation()));
        System.out.println("domain=" + (domain == type.getProtectionDomain())
                + ":" + (domain == Peer.class.getProtectionDomain())
                + ":" + (type.getClassLoader() == domain.getClassLoader()));
        System.out.println("presence=" + (certs != null)
                + ":" + (signers != null) + ":" + (classSigners != null));
        if (classSigners != null) {
            System.out.println("class-signers=" + classSigners.getClass().getName()
                    + ":" + (classSigners == type.getSigners())
                    + ":" + (classSigners == certs)
                    + ":" + (classSigners[0] == certs[0])
                    + ":" + (classSigners[0] == Peer.class.getSigners()[0]));
            System.out.println("source-signers=" + signers.length + ":"
                    + signers[0].getSignerCertPath().getCertificates().size() + ":"
                    + (signers[0].getTimestamp() == null)
                    + ":" + (certs[0] == signers[0].getSignerCertPath().getCertificates().get(0))
                    + ":" + ((X509Certificate) certs[0]).getSubjectX500Principal().getName());
            System.out.println("defensive=" + (certs != source.getCertificates())
                    + ":" + (signers != source.getCodeSigners())
                    + ":" + (signers[0] == source.getCodeSigners()[0])
                    + ":" + Arrays.equals(classSigners, certs));
            classSigners[0] = null;
            certs[0] = null;
            signers[0] = null;
            System.out.println("unchanged=" + (type.getSigners()[0] != null)
                    + ":" + (source.getCertificates()[0] != null)
                    + ":" + (source.getCodeSigners()[0] != null));
        }
        System.out.println("array/bootstrap=" + (CodeOriginProbe[].class.getSigners() == null)
                + ":" + (String.class.getSigners() == null) + ":" + (int.class.getSigners() == null));
        try (InputStream in = type.getResourceAsStream("/payload.txt")) {
            int total = 0;
            int value;
            while ((value = in.read()) != -1) total += value;
            System.out.println("payload=" + total);
        }
    }
}
