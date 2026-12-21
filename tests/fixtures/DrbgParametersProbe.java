import java.security.DrbgParameters;
import java.security.DrbgParameters.Capability;
import java.security.SecureRandomParameters;
import java.util.Arrays;

public class DrbgParametersProbe {
    public static void main(String[] args) {
        for (Capability capability : Capability.values()) {
            if (Capability.valueOf(capability.name()) != capability) throw new AssertionError();
            System.out.println(capability.name() + ":" + capability.toString() + ":"
                    + capability.supportsReseeding() + ":" + capability.supportsPredictionResistance());
        }
        byte[] input = {7, -1};
        var init = DrbgParameters.instantiation(128, Capability.PR_AND_RESEED, input);
        var next = DrbgParameters.nextBytes(-1, false, input);
        var reseed = DrbgParameters.reseed(true, input);
        input[0] = 42;
        init.getPersonalizationString()[1] = 42;
        next.getAdditionalInput()[1] = 42;
        reseed.getAdditionalInput()[1] = 42;
        System.out.println(init.getStrength() + ":" + init.getCapability() + ":" + init.toString());
        System.out.println(next.getStrength() + ":" + next.getPredictionResistance() + ":"
                + Arrays.toString(next.getAdditionalInput()));
        System.out.println(reseed.getPredictionResistance() + ":" + Arrays.toString(reseed.getAdditionalInput()));
        SecureRandomParameters params = DrbgParameters.instantiation(-1, Capability.NONE, null);
        System.out.println(params.toString());
        System.out.println(DrbgParameters.reseed(false, null).getAdditionalInput() == null);
        try {
            DrbgParameters.nextBytes(-2, true, null);
            throw new AssertionError();
        } catch (IllegalArgumentException ok) {
            System.out.println("strength");
        }
        try {
            DrbgParameters.instantiation(0, null, input);
            throw new AssertionError();
        } catch (NullPointerException ok) {
            System.out.println("capability");
        }
    }
}
