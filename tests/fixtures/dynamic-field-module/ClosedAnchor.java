package fieldaccess.closed;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public final class ClosedAnchor {
    public static Class<?> define() throws Exception {
        try (InputStream input = ClosedAnchor.class.getResourceAsStream("/closed-member.bin")) {
            return MethodHandles.lookup().defineClass(input.readAllBytes());
        }
    }
}
