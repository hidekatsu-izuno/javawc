package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiManagerExtensionProbe extends HttpServlet {
    public static class Base implements Extension {}

    public static class Registered extends Base {
        static int constructions;
        int requests;

        public Registered() { constructions++; }
    }

    public static class Repeated implements Extension {
        static int constructions;
        public Repeated() { constructions++; }
    }

    public static class Missing implements Extension {}

    @Inject BeanManager manager;

    private void unavailable(Class<? extends Extension> type) {
        try {
            manager.getExtension(type);
            throw new AssertionError(type.getName());
        } catch (IllegalArgumentException expected) {
            // Lookup requires the concrete service class.
        }
    }

    public String result() {
        if (Registered.constructions != 1) throw new AssertionError("extension startup");
        Registered extension = manager.getExtension(Registered.class);
        var repeated = manager.getExtension(Repeated.class);
        if (Repeated.constructions != 2
                || manager.getExtension(Repeated.class) != repeated)
            throw new AssertionError("repeated extension");
        unavailable(Base.class);
        unavailable(Extension.class);
        unavailable(Missing.class);
        if (manager.getExtension(Registered.class) != extension || Registered.constructions != 1)
            throw new AssertionError("extension identity");
        return "extension exact singleton " + ++extension.requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
