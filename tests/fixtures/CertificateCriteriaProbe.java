import java.io.ByteArrayInputStream;
import java.net.URI;
import java.security.cert.*;
import java.util.*;

@SuppressWarnings("deprecation")
public class CertificateCriteriaProbe {
    // Self-signed OpenSSL test certificate with SKI, AKI and two key purposes.
    static final String CERT = "MIIBpzCCAU2gAwIBAgIUfwN0XiizW4mb9WPDkF98l5zyn7QwCgYIKoZIzj0EAwIwGzEZMBcGA1UEAwwQc2VsZWN0b3IuZXhhbXBsZTAeFw0yNjEyMjAwMTU3MDRaFw0yNzAxMTkwMTU3MDRaMBsxGTAXBgNVBAMMEHNlbGVjdG9yLmV4YW1wbGUwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAQ1tyiodqDEhlOMx8v7V0BTxPk0WW0X1LtEtO1xMeupqp70+HmF/uz8gAir/SVzyAk32qPDnEKmi14Cf94Txmwwo28wbTAdBgNVHSUEFjAUBggrBgEFBQcDAQYIKwYBBQUHAwIwDAYDVR0TAQH/BAIwADAdBgNVHQ4EFgQUGIxy5JodehKi1Wg8SlG5nBnUlCkwHwYDVR0jBBgwFoAUGIxy5JodehKi1Wg8SlG5nBnUlCkwCgYIKoZIzj0EAwIDSAAwRQIhALDU8ygzmmH/MI4oWBv26fDJXVAv9Pyn7Y7ElUM/DimBAiAf2rdONpSvAB6544iijWmeAxuW6OhKXDIOrBaTnBwMRw==";

    public static void main(String[] args) throws Exception {
        LDAPCertStoreParameters ldap = new LDAPCertStoreParameters();
        System.out.println(ldap.getServerName() + ":" + ldap.getPort());
        System.out.println(new LDAPCertStoreParameters("example.org", 123).clone());
        URI uri = new URI("https://example.org/cert");
        URICertStoreParameters param = new URICertStoreParameters(uri);
        System.out.println(param + ":" + (param.getURI() == uri) + ":" + param.equals(param.clone())
                + ":" + (param.hashCode() == 7 * uri.hashCode()));
        X509Certificate cert = (X509Certificate) CertificateFactory.getInstance("X.509")
                .generateCertificate(new ByteArrayInputStream(Base64.getDecoder().decode(CERT)));
        System.out.println(cert.getSubjectDN().getName() + ":" + cert.getIssuerDN().getName());
        System.out.println(new TreeSet<>(cert.getCriticalExtensionOIDs()));
        System.out.println(new TreeSet<>(cert.getNonCriticalExtensionOIDs()));
        System.out.println(cert.hasUnsupportedCriticalExtension() + ":" + cert.getExtendedKeyUsage());
        X509CertSelector selector = new X509CertSelector();
        selector.setSubjectPublicKey(cert.getPublicKey());
        byte[] ski = unwrap(cert.getExtensionValue("2.5.29.14"));
        selector.setSubjectKeyIdentifier(ski);
        ski[0]++;
        selector.getSubjectKeyIdentifier()[0]++;
        selector.setAuthorityKeyIdentifier(unwrap(cert.getExtensionValue("2.5.29.35")));
        System.out.println(selector.match(cert));
        selector.setSubjectKeyIdentifier(ski);
        System.out.println(selector.match(cert));
        selector.setSubjectKeyIdentifier(null);
        selector.setAuthorityKeyIdentifier(new byte[0]);
        System.out.println(selector.match(cert));

        selector = new X509CertSelector();
        byte[] encoded = cert.getPublicKey().getEncoded();
        selector.setSubjectPublicKey(encoded);
        encoded[0] = 0;
        selector.setSubjectPublicKeyAlgID("1.2.840.10045.2.1");
        System.out.println(selector.getSubjectPublicKeyAlgID() + ":" + selector.match(cert));
        selector.setSubjectPublicKeyAlgID("1.2.840.113549.1.1.1");
        System.out.println(selector.match(cert));
        selector.setSubjectPublicKeyAlgID(null);
        selector.setSubjectPublicKey((byte[]) null);
        Date date = new Date(1234);
        selector.setPrivateKeyValid(date);
        date.setTime(2);
        selector.getPrivateKeyValid().setTime(3);
        System.out.println(selector.getPrivateKeyValid().getTime() + ":" + selector.match(cert));
        Set<String> usages = new HashSet<>(cert.getExtendedKeyUsage());
        selector.setExtendedKeyUsage(usages);
        usages.clear();
        System.out.println(selector.getExtendedKeyUsage().size() + ":" + selector.match(cert));
        selector.setExtendedKeyUsage(Set.of("1.2.3.4"));
        System.out.println(selector.match(cert));
        selector.setExtendedKeyUsage(Collections.emptySet());
        System.out.println(selector.getExtendedKeyUsage() == null);
        selector.setPolicy(Collections.emptySet());
        System.out.println(selector.getPolicy().size() + ":" + selector.match(cert));
        selector.setPolicy(null);
        System.out.println(selector.match(cert));
        try {
            selector.setPolicy(Set.of("invalid"));
            throw new AssertionError();
        } catch (java.io.IOException expected) {
            System.out.println("bad policy");
        }
    }

    static byte[] unwrap(byte[] octets) {
        if (octets[0] != 4 || octets[1] != octets.length - 2) throw new AssertionError();
        return Arrays.copyOfRange(octets, 2, octets.length);
    }
}
