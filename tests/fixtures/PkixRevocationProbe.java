import java.net.URI;
import java.security.cert.CertPathValidatorException;
import java.security.cert.Certificate;
import java.security.cert.Extension;
import java.security.cert.PKIXRevocationChecker;
import java.security.cert.PKIXRevocationChecker.Option;
import java.security.cert.X509Certificate;
import java.util.*;

public final class PkixRevocationProbe {
    private static final class Checker extends PKIXRevocationChecker {
        public void init(boolean forward) {}
        public boolean isForwardCheckingSupported() { return false; }
        public Set<String> getSupportedExtensions() { return null; }
        public void check(Certificate cert, Collection<String> unresolved) {}
        public List<CertPathValidatorException> getSoftFailExceptions() { return Collections.emptyList(); }
    }

    public static void main(String[] args) {
        Checker checker = new Checker();
        System.out.println(checker.getOcspResponder() == null && checker.getOcspResponderCert() == null);
        for (Option option : Option.values()) {
            System.out.println(option.ordinal() + ":" + Option.valueOf(option.name()));
        }
        checker.setOcspResponder(URI.create("https://example.org/status"));
        List<Extension> extensions = new ArrayList<>();
        extensions.add(null);
        checker.setOcspExtensions(extensions);
        extensions.clear();
        Set<Option> options = new HashSet<>();
        options.add(Option.NO_FALLBACK);
        checker.setOptions(options);
        options.clear();
        byte[] bytes = { 17, 21 };
        Map<X509Certificate, byte[]> responses = new HashMap<>();
        responses.put(null, bytes);
        checker.setOcspResponses(responses);
        responses.clear();
        bytes[0] = 0;
        PKIXRevocationChecker cloned = checker.clone();
        checker.setOcspResponder(null);
        checker.setOptions(null);
        checker.setOcspExtensions(null);
        checker.setOcspResponses(null);
        System.out.println(cloned.getOcspResponder() + ":" + cloned.getOcspExtensions().size());
        System.out.println(cloned.getOptions().contains(Option.NO_FALLBACK));
        try {
            cloned.getOptions().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        Map<X509Certificate, byte[]> view = cloned.getOcspResponses();
        view.get(null)[0] = 0;
        view.clear();
        System.out.println(cloned.getOcspResponses().get(null)[0]);
        System.out.println(checker.getOcspResponses().isEmpty() && checker.getOptions().isEmpty()
                && checker.getOcspExtensions().isEmpty());
    }
}
