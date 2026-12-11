package fieldaccess.opened;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public final class OpenAnchor {
    public static Class<?> define() throws Exception {
        try (InputStream input = OpenAnchor.class.getResourceAsStream("/open-member.bin")) {
            return MethodHandles.lookup().defineClass(input.readAllBytes());
        }
    }
}
