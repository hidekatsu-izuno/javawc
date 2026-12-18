package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Instance;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import jakarta.validation.ConstraintViolationException;
import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import java.io.IOException;

@Dependent
@WebServlet("/constructors")
public class ServletValidationConstructorProbe extends HttpServlet {
    @Dependent public static class Input {}
    @Dependent public static class Before {
        static int calls;
        @Inject public Before(@Null(message="before") Input value) {calls++;}
    }
    @Dependent public static class After {
        static int calls;
        @NotNull(message="after") String text;
        @Inject @Valid public After(Input value) {calls++;}
    }
    @Dependent public static class Good {
        static int calls;
        @Inject @NotNull public Good(@NotNull Input value) {calls++;}
        public Good(@Null String unused) {throw new AssertionError();}
    }
    @Inject Instance<Before> before;
    @Inject Instance<After> after;
    @Inject Instance<Good> good;

    String create(Instance<?> source) {
        try {
            return source.get()==null ? "null" : "ok";
        } catch (ConstraintViolationException e) {
            var v=e.getConstraintViolations().iterator().next();
            return v.getPropertyPath()+":"+v.getMessage()+":"+(v.getRootBean()==null)
                +":"+(v.getExecutableParameters()!=null)+":"+(v.getExecutableReturnValue()!=null);
        }
    }
    public String check() {
        return create(before)+"/"+create(after)+"/"+create(good)+"/"+Before.calls+":"+After.calls+":"+Good.calls;
    }
    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().println(check());
    }
}
