import java.io.IOException;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;
import javax.crypto.EncryptedPrivateKeyInfo;

public final class EncryptedOidProbe {
    public static void main(String[] args) throws Exception {
        for (String name : new String[] {"0.39.9", "1.39.9", "2.47.9", "2.48.9",
                "2.999.3", "2.999.268435456", "2.999.2147483647"}) {
            var original = new EncryptedPrivateKeyInfo(name, new byte[] {42});
            byte[] encoded = original.getEncoded();
            var decoded = new EncryptedPrivateKeyInfo(encoded);
            System.out.println(decoded.getAlgName() + " " + Arrays.toString(encoded));
        }
        for (String bad : new String[] {"0.40.7", "1.40.7", "3.0.1", "1..7", "1.2."}) {
            try {
                new EncryptedPrivateKeyInfo(bad, new byte[] {42});
                System.out.println("accepted " + bad);
            } catch (NoSuchAlgorithmException e) {
                System.out.println("invalid " + bad);
            }
        }
        for (byte[] oid : new byte[][] {{(byte) 0x80, 42}, {42, (byte) 0x81}}) {
            try {
                new EncryptedPrivateKeyInfo(new byte[] {
                    48, 9, 48, 4, 6, 2, oid[0], oid[1], 4, 1, 42});
                System.out.println("accepted DER");
            } catch (IOException e) {
                System.out.println("invalid DER");
            }
        }
    }
}
