import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public final class LateInvocationVerificationProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        for (String name : new String[] {"InvocationVerificationBase", "InvocationVerificationChild"}) {
            try (InputStream resource = LateInvocationVerificationProbe.class.getResourceAsStream("/" + name + ".bin")) {
                lookup.defineClass(resource.readAllBytes());
            }
        }
        try {
            System.out.println(InvocationVerificationCaller.value() != null);
        } catch (VerifyError error) {
            System.out.println(error.getClass().getSimpleName());
        }
    }
}

final class InvocationVerificationCaller {
    static InvocationVerificationBase value() {
        return new InvocationVerificationChild();
    }
}

class InvocationVerificationBase {}

class InvocationVerificationChild extends InvocationVerificationBase {}
