import java.io.IOException;
import java.security.*;
import java.security.spec.*;
import java.util.Arrays;
import javax.crypto.spec.*;

public class ParameterServiceProbe {
    static class Guest extends Provider {
        Guest() {
            super("GuestParams", "1", "Test");
            putService(new Service(this, "AlgorithmParameters", "Example", Params.class.getName(), null, null));
            putService(new Service(this, "AlgorithmParameterGenerator", "Example", Generator.class.getName(), null, null));
        }
    }

    public static class Params extends AlgorithmParametersSpi {
        byte[] value;
        protected void engineInit(AlgorithmParameterSpec spec) {
            value = ((IvParameterSpec) spec).getIV();
        }
        protected void engineInit(byte[] data) { value = data.clone(); }
        protected void engineInit(byte[] data, String format) throws IOException {
            if (!"raw".equals(format)) throw new IOException("unknown format");
            engineInit(data);
        }
        protected byte[] engineGetEncoded() { return value.clone(); }
        protected byte[] engineGetEncoded(String format) { return new byte[]{(byte) format.length(), value[0]}; }
        protected <T extends AlgorithmParameterSpec> T engineGetParameterSpec(Class<T> type) {
            return type.cast(new IvParameterSpec(value));
        }
        protected String engineToString() { return "custom:" + value.length; }
    }

    public static class Generator extends AlgorithmParameterGeneratorSpi {
        int size = 3;
        protected void engineInit(int size, SecureRandom random) {
            if (random == null) throw new AssertionError();
            this.size = size;
        }
        protected void engineInit(AlgorithmParameterSpec spec, SecureRandom random) {
            size = ((IvParameterSpec) spec).getIV().length;
        }
        protected AlgorithmParameters engineGenerateParameters() {
            try {
                AlgorithmParameters result = AlgorithmParameters.getInstance("Example");
                result.init(new IvParameterSpec(new byte[size]));
                return result;
            } catch (Exception e) { throw new AssertionError(e); }
        }
    }

    public static void main(String[] args) throws Exception {
        Provider guest = new Guest();
        AlgorithmParameters param = AlgorithmParameters.getInstance("Example", guest);
        System.out.println(param.getProvider() == guest);
        System.out.println(param.toString() == null);
        try { param.getEncoded(); throw new AssertionError(); }
        catch (IOException e) { System.out.println("not initialized"); }
        try { param.init(new byte[0], "bad"); throw new AssertionError(); }
        catch (IOException e) { System.out.println(e.getMessage()); }
        param.init(new byte[]{23, 42}, "raw");
        System.out.println(param + ":" + Arrays.toString(param.getEncoded("raw")));
        System.out.println(Arrays.toString(param.getParameterSpec(IvParameterSpec.class).getIV()));
        try { param.init(new byte[0]); throw new AssertionError(); }
        catch (IOException e) { System.out.println("already initialized"); }
        Security.addProvider(guest);
        try {
            AlgorithmParameterGenerator g = AlgorithmParameterGenerator.getInstance("Example", "GuestParams");
            System.out.println(g.getAlgorithm() + ":" + (g.getProvider() == guest));
            g.init(5);
            System.out.println(g.generateParameters());
            g.init(new IvParameterSpec(new byte[7]), new SecureRandom());
            System.out.println(g.generateParameters().getEncoded().length);
            System.out.println(AlgorithmParameterGenerator.getInstance("Example").getProvider() == guest);
        } finally { Security.removeProvider(guest.getName()); }
        AlgorithmParameters aes = AlgorithmParameters.getInstance("AES", Security.getProvider("SunJCE"));
        aes.init(new IvParameterSpec(new byte[16]));
        System.out.println(aes.getProvider().getName() + aes);
        AlgorithmParameters gcm = AlgorithmParameters.getInstance("GCM");
        gcm.init(new GCMParameterSpec(128, new byte[]{0,1,2,3,4,5,6,7,8,9,10,11}));
        System.out.println(gcm);
    }
}
