import java.security.*;
import javax.crypto.*;

public final class CryptoProviderProbe {
    public static void main(String[] args) throws Exception {
        Provider sun = Security.getProvider("SunJCE");
        System.out.println(Cipher.getInstance("AES", sun).getProvider() == sun);
        System.out.println(Mac.getInstance("HmacSHA256", "SunJCE").getProvider() == sun);
        System.out.println(Mac.getInstance("HmacSHA256", sun).getMacLength());
        System.out.println(SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256", sun).getProvider() == sun);
        System.out.println(new NullCipher().getProvider() == null);
        System.out.println(Cipher.getMaxAllowedKeyLength("AES/GCM/NoPadding"));
        System.out.println(Cipher.getMaxAllowedParameterSpec("AES") == null);
        try { Cipher.getMaxAllowedKeyLength("AES/CBC"); }
        catch (NoSuchAlgorithmException expected) { System.out.println("missing padding"); }
        try { Mac.getInstance("HmacSHA256", "not-installed"); }
        catch (NoSuchProviderException expected) { System.out.println("missing provider"); }
        try { Cipher.getInstance("AES", (Provider)null); }
        catch (IllegalArgumentException expected) { System.out.println("null provider"); }
    }
}
