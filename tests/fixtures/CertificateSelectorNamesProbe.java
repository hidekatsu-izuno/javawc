import java.io.IOException;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.cert.X509CertSelector;
import java.util.Collection;
import java.util.List;

public class CertificateSelectorNamesProbe {
    public static void main(String[] args) throws Exception {
        Certificate cert = CertificateFactory.getInstance("X.509")
                .generateCertificate(CertificateSelectorNamesProbe.class.getResourceAsStream("/actual.cer"));
        X509CertSelector selector = new X509CertSelector();
        System.out.println(selector.getSubjectAlternativeNames() == null);
        selector.addSubjectAlternativeName(2, "JAVAWC.test");
        selector.addSubjectAlternativeName(2, "JAVAWC.test");
        System.out.println(selector.getSubjectAlternativeNames().size() + ":" + selector.match(cert));
        X509CertSelector copy = (X509CertSelector) selector.clone();
        selector.addSubjectAlternativeName(2, "absent.test");
        System.out.println(selector.match(cert) + ":" + copy.match(cert));
        selector.setMatchAllSubjectAltNames(false);
        System.out.println(selector.match(cert));

        byte[] ip = {4, 4, 127, 0, 0, 1};
        selector.setSubjectAlternativeNames(List.of(List.of(7, ip)));
        ip[5] = 2;
        Collection<List<?>> names = selector.getSubjectAlternativeNames();
        ((byte[]) names.iterator().next().get(1))[5] = 3;
        names.clear();
        System.out.println(selector.match(cert) + ":" + selector.getSubjectAlternativeNames().size());
        selector.addSubjectAlternativeName(7, ip);
        selector.setMatchAllSubjectAltNames(true);
        System.out.println(selector.match(cert));
        try {
            selector.setSubjectAlternativeNames(List.of(List.of(2, "ok.test"), List.of(9, "invalid")));
            throw new AssertionError("invalid name type");
        } catch (IOException expected) {
            System.out.println(selector.getSubjectAlternativeNames().size());
        }
        selector.setSubjectAlternativeNames(null);
        System.out.println(selector.getSubjectAlternativeNames() == null && selector.match(cert));
    }
}
