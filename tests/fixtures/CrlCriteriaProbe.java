import java.io.ByteArrayInputStream;
import java.math.BigInteger;
import java.security.SignatureException;
import java.security.cert.*;
import java.util.Base64;
import java.util.Date;
import javax.security.auth.x500.X500Principal;

public class CrlCriteriaProbe {
    // Self-signed test CA and its CRL number 7. Serial 42 was revoked for key compromise.
    private static final String CA = "MIIDAzCCAeugAwIBAgIUKQwpo1WCyThGzV0hT3LonQrF5g0wDQYJKoZIhvcNAQELBQAwETEPMA0GA1UEAwwGVGVzdENBMB4XDTI2MTIyMDAyNTM1M1oXDTI3MDExOTAyNTM1M1owETEPMA0GA1UEAwwGVGVzdENBMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAg/DfhJTute9uiif6ELyBe6rlVaTI8v4jYP8fqjD+1jeVFSc9BX47c1UY/0DnczdK6S0U577fsZaHW8AdHpb6/8kr1i6sfE+Q1CCrBxQdxZ2o5qBRkP7k8GJQRAn1v6LHw0zPViASDQzOytB9KJpEUTZdw10K5LG6Eat4GHCOt9ne5fyMkShq+bVK4AP3mFhvm0zdzgnE5K8zmaLJO3caluFeFhXGOi+7ATeYsAgJzTHXGV/5y2FUuUH/T9QsnjFWdKdHmst7hzqwZQ5Wbj6tXQVq2fRRdunylxSlx4PMGjMpxbxC0K8SVV3AWBZpNuC8orgMjSu8wH8zculKwdLuawIDAQABo1MwUTAdBgNVHQ4EFgQU/RdZBqNuiZ5Nog/YfYi3O4wSg+AwHwYDVR0jBBgwFoAU/RdZBqNuiZ5Nog/YfYi3O4wSg+AwDwYDVR0TAQH/BAUwAwEB/zANBgkqhkiG9w0BAQsFAAOCAQEAFuSEaAb4HejKTWjzsS/LhUmPHDsj9ly9GMoicxJxc6sZF9BOAcHcnEhH82/EpUz32N0JmRllJe8ON7WpZuXt5CKOTVNDJlHSh3v1YUMyPXG1l5xsnCcpQAWIExq50Rp3/dYGdn6tBcZ8MA2qJJ2dXWHQskNWiFetffSZQMtm/Tz7SrwN9fKsrPrzW2j1kP2F1PkvLopJpO9txTr+MG3NgD2GARTwQLGsUxrG33u4xKJsFvkWC2XyRi4my6uLzL3x9XrGGUCB0tyH+Jqw27tgkJ+Wmdcd+wOHkzVipWHTFV6EPEt0SdppEA2Oz8aJva2QxIQFjtPjEtJ+TUxBKqGtFA==";
    private static final String LIST = "MIIBjTB3AgEBMA0GCSqGSIb3DQEBCwUAMBExDzANBgNVBAMMBlRlc3RDQRcNMjYxMjIwMDI1MzUzWhcNMjYxMjI1MDI1MzUzWjAiMCACASoXDTI1MTIwOTEzMDAwMFowDDAKBgNVHRUEAwoBAaAOMAwwCgYDVR0UBAMCAQcwDQYJKoZIhvcNAQELBQADggEBAE1cH6ZdyfwPjZgnDqmOjGzGZoNRRTLJIMHToeRsZ3K5mwfhWBh9XvKmDhQbKggp8UUQhaxL7L8kUreXDWkQ2GlBLz8qBS9lFXqn+AHF88fTXyn7IGFGt22eqwxRaDjsTJQa/nOT00za7bl46Ofbh/mL4oJP5unCkPWZ9abInUmYMrTVqDzPko9QFI77b+TscwF68OYCdTyxAZ6Ci8WpiEbHjdv23Eg0geQXgCcbNYxaq/QgYEHssPXeAe40z8PtaTYT/ZakcEtuy5HHP1UAy0u2rn6KzkzFGEMLokRp5xHGrt5CmXKx14nFQbmYjlbc3ecPAHFqhWTd6n7DmEKI8hA=";

    public static void main(String[] args) throws Exception {
        CertificateFactory factory = CertificateFactory.getInstance("X.509");
        Certificate ca = factory.generateCertificate(new ByteArrayInputStream(Base64.getDecoder().decode(CA)));
        byte[] bytes = Base64.getDecoder().decode(LIST);
        X509CRL crl = (X509CRL) factory.generateCRL(new ByteArrayInputStream(bytes));
        crl.verify(ca.getPublicKey());
        System.out.println(crl.getSigAlgOID());
        System.out.println(crl.getVersion());
        System.out.println(crl.getRevokedCertificates().size());
        X509CRLEntry entry = crl.getRevokedCertificate(BigInteger.valueOf(42));
        System.out.println(entry.getRevocationDate().getTime());
        System.out.println(entry.getRevocationReason() == CRLReason.KEY_COMPROMISE);
        System.out.println(crl.getRevokedCertificates().contains(entry));
        X509CRLSelector selector = new X509CRLSelector();
        selector.addIssuer(new X500Principal("CN=TestCA"));
        selector.setMinCRLNumber(BigInteger.valueOf(7));
        selector.setMaxCRLNumber(BigInteger.valueOf(7));
        Date start = crl.getThisUpdate();
        selector.setDateAndTime(start);
        start.setTime(0);
        selector.getDateAndTime().setTime(0);
        System.out.println(selector.match(crl));
        X509CRLSelector copy = (X509CRLSelector) selector.clone();
        copy.addIssuerName("CN=Other");
        System.out.println(selector.getIssuers().size());
        System.out.println(copy.getIssuerNames().size());
        copy.setDateAndTime(crl.getNextUpdate());
        System.out.println(copy.match(crl));
        copy.setDateAndTime(new Date(crl.getNextUpdate().getTime() + 1));
        System.out.println(copy.match(crl));
        selector.setMinCRLNumber(BigInteger.valueOf(8));
        System.out.println(selector.match(crl));
        selector.setMinCRLNumber(null);
        selector.setMaxCRLNumber(BigInteger.valueOf(6));
        System.out.println(selector.match(crl));
        selector.setMaxCRLNumber(null);
        selector.setIssuerNames(null);
        selector.addIssuerName("CN=Other");
        System.out.println(selector.match(crl));
        bytes[bytes.length - 1] ^= 1;
        X509CRL invalid = (X509CRL) factory.generateCRL(new ByteArrayInputStream(bytes));
        try {
            invalid.verify(ca.getPublicKey());
            throw new AssertionError();
        } catch (SignatureException expected) {
            System.out.println("invalid signature");
        }
    }
}
