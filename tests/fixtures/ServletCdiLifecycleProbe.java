package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;

@WebServlet("/")
@Dependent
public class ServletCdiLifecycleProbe extends HttpServlet {
    static String trace;

    public static class Root {
        @PostConstruct private void start() { trace += "A"; }
        @PreDestroy private void stop() { trace += "a"; }
    }

    public static class Parent extends Root {
        @PostConstruct protected void begin() { trace += "B"; }
        @PreDestroy protected void end() { trace += "b"; }
    }

    public static class Middle extends Parent {
        @Override protected void begin() { trace += "!"; }
        @Override protected void end() { trace += "!"; }
    }

    @Dependent public static class Hidden extends Middle {
        @PostConstruct private void start() { trace += "C"; }
        @PreDestroy private void stop() { trace += "c"; }
    }

    @Dependent public static class Replaced extends Parent {
        @Override @PostConstruct protected void begin() { trace += "D"; }
        @Override @PreDestroy protected void end() { trace += "d"; }
    }

    @Inject Instance<Hidden> hidden;
    @Inject Instance<Replaced> replaced;

    public String exercise() {
        trace = "";
        hidden.destroy(hidden.get());
        trace += "/";
        replaced.destroy(replaced.get());
        return trace;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().print(exercise());
    }
}
