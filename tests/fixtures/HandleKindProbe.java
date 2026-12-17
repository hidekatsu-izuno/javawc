import java.lang.constant.DirectMethodHandleDesc.Kind;
import static java.lang.constant.ConstantDescs.*;

public class HandleKindProbe {
    public static void main(String[] args) {
        for (Kind k : Kind.values()) {
            System.out.println(k.name() + ":" + k.refKind + ":" + k.isInterface);
            if (Kind.valueOf(k.name()) != k || Kind.valueOf(k.refKind, k.isInterface) != k)
                throw new AssertionError(k);
        }
        for (int i = 1; i <= 9; i++) {
            System.out.println(Kind.valueOf(i) + ":" + Kind.valueOf(i, false) + ":" + Kind.valueOf(i, true));
        }
        System.out.println(BSM_INVOKE.kind());
        try { Kind.valueOf(0); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { Kind.valueOf(10, true); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
