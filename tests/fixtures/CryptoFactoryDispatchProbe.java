import java.security.AlgorithmParameters;
import java.security.SecureRandom;
import javax.crypto.spec.IvParameterSpec;

// No constructors or ciphers should cause either factory result to be linked.
public class CryptoFactoryDispatchProbe {
    public static void main(String[] args) throws Exception {
        AlgorithmParameters parameters = AlgorithmParameters.getInstance("AES");
        System.out.println(parameters.getAlgorithm());
        parameters.init(new IvParameterSpec(new byte[16]));
        System.out.println(parameters.getEncoded().length);
        SecureRandom random = SecureRandom.getInstance("SHA1PRNG");
        System.out.println(random.getAlgorithm());
        random.setSeed(1L);
        System.out.println(random.nextInt());
    }
}
