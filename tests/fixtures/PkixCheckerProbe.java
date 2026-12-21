import java.security.cert.*;
import java.util.*;

public class PkixCheckerProbe {
    static final class Checker extends PKIXCertPathChecker {
        boolean reject;
        int count;
        public void init(boolean forward) {
            count = 0;
            System.out.println("init=" + forward);
        }
        public Set<String> getSupportedExtensions() { return null; }
        public boolean isForwardCheckingSupported() { return false; }
        public void check(Certificate cert, Collection<String> unresolved) throws CertPathValidatorException {
            X509Certificate x = (X509Certificate) cert;
            System.out.println(++count + ":" + x.getSerialNumber() + ":" + unresolved.isEmpty());
            if (reject && count == 2) throw new CertPathValidatorException("denied");
        }
    }

    public static void main(String[] args) throws Exception {
        X509Certificate leaf = PkixBuilderProbe.cert("Leaf");
        CertPath path = CertificateFactory.getInstance("X.509")
                .generateCertPath(Arrays.asList(leaf, PkixBuilderProbe.cert("Inter")));
        PKIXParameters params = new PKIXParameters(Collections.singleton(
                new TrustAnchor(PkixBuilderProbe.cert("Root"), null)));
        params.setRevocationEnabled(false);
        Checker checker = new Checker();
        CertPathChecker api = checker;
        api.check(leaf);
        params.addCertPathChecker(null);
        params.setCertPathCheckers(Collections.singletonList(checker));
        checker.reject = true;
        List<PKIXCertPathChecker> read = params.getCertPathCheckers();
        ((Checker) read.get(0)).reject = true;
        try {
            read.clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        CertPathValidator validator = CertPathValidator.getInstance("PKIX");
        PKIXParameters copy = (PKIXParameters) params.clone();
        params.setCertPathCheckers(null);
        params.addCertPathChecker(checker);
        validator.validate(path, copy);
        try {
            validator.validate(path, params);
            throw new AssertionError();
        } catch (CertPathValidatorException e) {
            System.out.println(e.getMessage() + ":" + e.getReason() + ":" + e.getIndex()
                    + ":" + (e.getCertPath() == path) + ":" + (e.getCause() instanceof CertPathValidatorException));
        }
    }
}
