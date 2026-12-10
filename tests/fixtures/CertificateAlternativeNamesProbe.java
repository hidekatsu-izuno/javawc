import java.io.InputStream;
import java.security.Principal;
import java.security.PublicKey;
import java.security.cert.CertificateFactory;
import java.security.cert.CertificateParsingException;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.Collection;
import java.util.Date;
import java.util.List;
import java.util.Set;

public final class CertificateAlternativeNamesProbe {
    private static X509Certificate certificate(String name) throws Exception {
        try (InputStream in = CertificateAlternativeNamesProbe.class.getResourceAsStream(name)) {
            if (in == null) {
                throw new AssertionError("Missing certificate fixture " + name);
            }
            return (X509Certificate) CertificateFactory.getInstance("X.509").generateCertificate(in);
        }
    }

    private static String value(Object input) {
        if (!(input instanceof byte[])) {
            return String.valueOf(input);
        }
        StringBuilder out = new StringBuilder();
        for (byte unit : (byte[]) input) {
            out.append(Character.forDigit((unit >> 4) & 15, 16));
            out.append(Character.forDigit(unit & 15, 16));
        }
        return out.toString();
    }

    private static void show(String name, Collection<List<?>> rows) {
        for (List<?> row : rows) {
            StringBuilder out = new StringBuilder(name);
            for (Object item : row) {
                out.append('|').append(value(item));
            }
            System.out.println(out);
        }
    }

    private static byte[] otherName(Collection<List<?>> names) {
        for (List<?> row : names) {
            if (Integer.valueOf(0).equals(row.get(0))) {
                return (byte[]) row.get(1);
            }
        }
        throw new AssertionError("Missing otherName");
    }

    public static void main(String[] args) throws Exception {
        X509Certificate named = certificate("/names.der");
        show("subject", named.getSubjectAlternativeNames());
        show("issuer", named.getIssuerAlternativeNames());
        System.out.println("encoded-extension|" + value(named.getExtensionValue("2.5.29.18")));
        System.out.println("missing-extension|" + (named.getExtensionValue("2.5.29.255") == null));
        X509Certificate absent = certificate("/absent.der");
        System.out.println("absent|" + (absent.getSubjectAlternativeNames() == null)
                + "|" + (absent.getIssuerAlternativeNames() == null));

        Collection<List<?>> collection = named.getSubjectAlternativeNames();
        try {
            collection.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("collection-immutable");
        }
        try {
            collection.iterator().next().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("entry-immutable");
        }
        byte[] other = otherName(collection);
        int original = other[0] & 255;
        other[0] = 0;
        System.out.println("defensive|" + (otherName(named.getSubjectAlternativeNames())[0] == original));

        X509Certificate fromProvider = new ProviderCertificate(named.getExtensionValue("2.5.29.18"));
        show("provider", fromProvider.getIssuerAlternativeNames());
        try {
            new ProviderCertificate(new byte[] {4, 2, 0x30, 0}).getSubjectAlternativeNames();
        } catch (CertificateParsingException expected) {
            System.out.println("malformed|" + expected.getMessage()
                    + "|" + expected.getCause().getClass().getName());
        }
        Throwable cause = new IllegalArgumentException("bad-syntax");
        CertificateParsingException failure = new CertificateParsingException(cause);
        CertificateParsingException withMessage = new CertificateParsingException("invalid", cause);
        System.out.println("constructors|" + new CertificateParsingException().getMessage()
                + "|" + new CertificateParsingException("direct").getMessage()
                + "|" + failure.getMessage() + "|" + (failure.getCause() == cause)
                + "|" + withMessage.getMessage() + "|" + (withMessage.getCause() == cause));
        if (args.length != 0) {
            Collection<List<?>> rare = certificate("/rare.der").getSubjectAlternativeNames();
            if (rare == null) {
                System.out.println("rare|absent");
            } else {
                show("rare", rare);
            }
        }
    }

    private static final class ProviderCertificate extends X509Certificate {
        private final byte[] extension;

        ProviderCertificate(byte[] extension) {
            this.extension = extension;
        }

        @Override public byte[] getExtensionValue(String oid) {
            return oid.equals("2.5.29.17") || oid.equals("2.5.29.18")
                    ? Arrays.copyOf(extension, extension.length) : null;
        }

        @Override public boolean hasUnsupportedCriticalExtension() { return false; }
        @Override public Set<String> getCriticalExtensionOIDs() { return null; }
        @Override public Set<String> getNonCriticalExtensionOIDs() { return null; }
        @Override public void checkValidity() { }
        @Override public void checkValidity(Date date) { }
        @Override public int getVersion() { return 3; }
        @Override public java.math.BigInteger getSerialNumber() { return java.math.BigInteger.ONE; }
        @SuppressWarnings("deprecation")
        @Override public Principal getIssuerDN() { return null; }
        @SuppressWarnings("deprecation")
        @Override public Principal getSubjectDN() { return null; }
        @Override public Date getNotBefore() { return new Date(0); }
        @Override public Date getNotAfter() { return new Date(0); }
        @Override public byte[] getTBSCertificate() { return new byte[0]; }
        @Override public byte[] getSignature() { return new byte[0]; }
        @Override public String getSigAlgName() { return "SHA256withRSA"; }
        @Override public String getSigAlgOID() { return "1.2.840.113549.1.1.11"; }
        @Override public byte[] getSigAlgParams() { return null; }
        @Override public boolean[] getIssuerUniqueID() { return null; }
        @Override public boolean[] getSubjectUniqueID() { return null; }
        @Override public boolean[] getKeyUsage() { return null; }
        @Override public int getBasicConstraints() { return -1; }
        @Override public byte[] getEncoded() { return new byte[0]; }
        @Override public void verify(PublicKey key) { }
        @Override public void verify(PublicKey key, String provider) { }
        @Override public String toString() { return "test provider certificate"; }
        @Override public PublicKey getPublicKey() { return null; }
    }
}
