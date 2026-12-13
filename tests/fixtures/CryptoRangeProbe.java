import java.nio.ByteBuffer;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.Signature;
import java.util.Arrays;
import javax.crypto.AEADBadTagException;
import javax.crypto.Cipher;
import javax.crypto.Mac;
import javax.crypto.ShortBufferException;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.IvParameterSpec;
import javax.crypto.spec.SecretKeySpec;

public class CryptoRangeProbe {
    static void hashes(byte[] data) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(data, 5, 97, "HmacSHA256"));
        for (int n : new int[]{0, 1, 8191, 8192, 8193, 32769}) {
            digest.update(data, 3, n);
            mac.update(data, 3, n);
            byte[] hash = digest.digest();
            byte[] tag = mac.doFinal();
            ByteBuffer bytes = ByteBuffer.wrap(data, 3, n).asReadOnlyBuffer();
            digest.update(bytes);
            bytes.position(3);
            mac.update(bytes);
            if (!Arrays.equals(hash, digest.digest()) || !Arrays.equals(tag, mac.doFinal())) {
                throw new AssertionError();
            }
            System.out.println(n + " " + bytes.position() + " " + Arrays.hashCode(hash)
                    + " " + Arrays.hashCode(tag));
        }
    }

    static void overlap(byte[] data) throws Exception {
        Cipher cipher = Cipher.getInstance("AES/CBC/PKCS5Padding");
        cipher.init(Cipher.ENCRYPT_MODE, new SecretKeySpec(data, 3, 16, "AES"),
                new IvParameterSpec(data, 20, 16));
        byte[] expected = cipher.doFinal(data, 7, 32769);
        byte[] copy = data.clone();
        try {
            cipher.doFinal(copy, 7, 32769, new byte[32], 0);
            throw new AssertionError();
        } catch (ShortBufferException ex) {
            if (!Arrays.equals(data, copy)) throw new AssertionError();
        }
        int n = cipher.doFinal(copy, 7, 32769, copy, 13);
        if (!Arrays.equals(expected, Arrays.copyOfRange(copy, 13, 13 + n))) {
            throw new AssertionError();
        }
        System.out.println(n + " " + Arrays.hashCode(copy));
    }

    static void authenticated(byte[] data) throws Exception {
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        SecretKeySpec key = new SecretKeySpec(data, 3, 16, "AES");
        GCMParameterSpec params = new GCMParameterSpec(128, data, 19, 12);
        cipher.init(Cipher.ENCRYPT_MODE, key, params);
        cipher.updateAAD(data, 31, 17);
        byte[] encrypted = cipher.doFinal(data, 51, 32749);
        byte[] result = new byte[data.length];
        cipher.init(Cipher.DECRYPT_MODE, key, params);
        cipher.updateAAD(data, 31, 17);
        int split = encrypted.length - 7;
        if (cipher.update(encrypted, 0, split, result, 3) != 0) throw new AssertionError();
        int n = cipher.doFinal(encrypted, split, 7, result, 3);
        if (!Arrays.equals(Arrays.copyOfRange(data, 51, data.length),
                Arrays.copyOfRange(result, 3, 3 + n))) throw new AssertionError();
        System.out.println(n + " " + Arrays.hashCode(encrypted));
        encrypted[encrypted.length - 1] ^= 1;
        byte[] expected = new byte[result.length];
        Arrays.fill(expected, (byte) 93);
        Arrays.fill(expected, 3, 3 + n, (byte) 0);
        for (int cut : new int[]{0, 4097, split, encrypted.length}) {
            Arrays.fill(result, (byte) 93);
            cipher.init(Cipher.DECRYPT_MODE, key, params);
            cipher.updateAAD(data, 31, 17);
            if (cut > 0 && cipher.update(encrypted, 0, cut, result, 3) != 0) throw new AssertionError();
            try {
                if (cut == encrypted.length) cipher.doFinal(result, 3);
                else cipher.doFinal(encrypted, cut, encrypted.length - cut, result, 3);
                throw new AssertionError();
            } catch (AEADBadTagException ex) {
                if (!Arrays.equals(expected, result)) throw new AssertionError("array " + cut);
            }
        }

        // Output starting inside unread ciphertext uses a temporary buffer.
        byte[] shared = encrypted.clone();
        cipher.init(Cipher.DECRYPT_MODE, key, params);
        cipher.updateAAD(data, 31, 17);
        try {
            cipher.doFinal(shared, 0, shared.length, shared, 3);
            throw new AssertionError();
        } catch (AEADBadTagException ex) {
            if (!Arrays.equals(shared, encrypted)) throw new AssertionError("shared");
        }

        cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(96, data, 19, 12));
        Arrays.fill(result, (byte) 93);
        Arrays.fill(expected, (byte) 93);
        Arrays.fill(expected, 3, 3 + 17, (byte) 0);
        try {
            cipher.doFinal(new byte[29], 0, 29, result, 3);
            throw new AssertionError();
        } catch (AEADBadTagException ex) {
            if (!Arrays.equals(expected, result)) throw new AssertionError("96-bit tag");
        }

        for (int mode = 0; mode < 4; mode++) {
            Arrays.fill(result, (byte) 93);
            ByteBuffer in = ByteBuffer.wrap(encrypted);
            if ((mode & 1) != 0) in = in.asReadOnlyBuffer();
            ByteBuffer out = ByteBuffer.wrap(result);
            if ((mode & 2) != 0) {
                out = ByteBuffer.allocateDirect(result.length);
                out.put(result);
            }
            out.position(3);
            out.limit(3 + n + 1);
            cipher.init(Cipher.DECRYPT_MODE, key, params);
            cipher.updateAAD(data, 31, 17);
            try {
                cipher.doFinal(in, out);
                throw new AssertionError();
            } catch (AEADBadTagException ex) {
                if (in.position() != 0 || out.position() != 3) throw new AssertionError();
                out.clear();
                out.get(result);
                // Read-only heap input with heap output uses a temporary array.
                Arrays.fill(expected, (byte) 93);
                if (mode != 1) Arrays.fill(expected, mode >= 2 ? 0 : 3, 3 + n, (byte) 0);
                if (!Arrays.equals(expected, result)) throw new AssertionError("buffer " + mode);
            }
        }

        for (int len : new int[]{0, 15, 16, 17, 31}) {
            byte[] markers = new byte[40];
            Arrays.fill(markers, (byte) 93);
            ByteBuffer storage = ByteBuffer.allocateDirect(markers.length);
            storage.put(markers);
            storage.position(4);
            ByteBuffer view = storage.slice();
            view.position(6);
            cipher.init(Cipher.DECRYPT_MODE, key, params);
            try {
                cipher.doFinal(ByteBuffer.wrap(new byte[len]), view);
                throw new AssertionError();
            } catch (AEADBadTagException ex) {
                if (len >= 16) Arrays.fill(markers, 4, 4 + 6 + len - 16, (byte) 0);
                for (int i = 0; i < markers.length; i++) {
                    if (storage.get(i) != markers[i]) throw new AssertionError("slice " + len);
                }
            }
        }
    }

    static void signatures(byte[] data) throws Exception {
        KeyPairGenerator generator = KeyPairGenerator.getInstance("RSA");
        generator.initialize(2048);
        KeyPair keys = generator.generateKeyPair();
        Signature signature = Signature.getInstance("SHA256withRSA");
        signature.initSign(keys.getPrivate());
        signature.update(data, 3, 32769);
        byte[] signed = new byte[270];
        int n = signature.sign(signed, 5, 260);
        signature.initVerify(keys.getPublic());
        signature.update(data, 3, 8191);
        signature.update(data, 8194, 24578);
        if (!signature.verify(signed, 5, n)) throw new AssertionError();
        signature.update(data, 3, 32768);
        if (signature.verify(signed, 5, n)) throw new AssertionError();
        System.out.println("verified " + n);
    }

    public static void main(String[] args) throws Exception {
        byte[] data = new byte[32800];
        for (int i = 0; i < data.length; i++) data[i] = (byte)(i * 73 + i / 251);
        hashes(data);
        overlap(data);
        authenticated(data);
        signatures(data);
    }
}
