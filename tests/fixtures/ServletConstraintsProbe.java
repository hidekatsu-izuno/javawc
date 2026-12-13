import jakarta.servlet.*;
import jakarta.servlet.annotation.*;
import jakarta.servlet.annotation.ServletSecurity.EmptyRoleSemantic;
import jakarta.servlet.annotation.ServletSecurity.TransportGuarantee;
import java.util.List;

@ServletSecurity(value = @HttpConstraint(rolesAllowed = {"reader"},
        transportGuarantee = TransportGuarantee.CONFIDENTIAL),
        httpMethodConstraints = {
            @HttpMethodConstraint(value = "DELETE", emptyRoleSemantic = EmptyRoleSemantic.DENY),
            @HttpMethodConstraint(value = "POST", rolesAllowed = {"writer"})
        })
public class ServletConstraintsProbe {
    @ServletSecurity
    static class Defaults {}

    static void show(HttpConstraintElement element) {
        System.out.println(element.getEmptyRoleSemantic().name() + " " +
                element.getTransportGuarantee().name() + " " + element.getRolesAllowed().length);
        for (String role : element.getRolesAllowed()) System.out.println(role);
    }

    static void showMethods(ServletSecurityElement element) {
        show(element);
        System.out.println(element.getMethodNames().size() + " " + element.getMethodNames().contains("POST"));
        for (String name : new String[]{"DELETE", "POST"}) {
            for (HttpMethodConstraintElement entry : element.getHttpMethodConstraints()) {
                if (entry.getMethodName().equals(name)) {
                    System.out.println(name);
                    show(entry);
                }
            }
        }
        element.getMethodNames().clear();
        element.getHttpMethodConstraints().clear();
        System.out.println(element.getMethodNames().size() + " " + element.getHttpMethodConstraints().size());
    }

    public static void main(String[] args) {
        var base = new HttpConstraintElement(TransportGuarantee.CONFIDENTIAL, "a", "b");
        var post = new HttpMethodConstraintElement("POST", base);
        var delete = new HttpMethodConstraintElement("DELETE");
        show(new HttpConstraintElement());
        show(new HttpConstraintElement(EmptyRoleSemantic.PERMIT, TransportGuarantee.NONE, "explicit"));
        System.out.println(new HttpConstraintElement(TransportGuarantee.NONE, (String[]) null)
                .getRolesAllowed() == null);
        System.out.println(new ServletSecurityElement(base, null).getMethodNames().size());
        try {
            new ServletSecurityElement((HttpConstraintElement) null);
        } catch (NullPointerException expected) { System.out.println("null constraint"); }
        show(new HttpConstraintElement(EmptyRoleSemantic.DENY));
        show(new ServletSecurityElement(base));
        showMethods(new ServletSecurityElement());
        showMethods(new ServletSecurityElement(List.of(post, delete)));
        showMethods(new ServletSecurityElement(base, List.of(delete, post)));
        try {
            new HttpConstraintElement(EmptyRoleSemantic.DENY, TransportGuarantee.NONE, "guest");
        } catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try {
            new HttpMethodConstraintElement("");
        } catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try {
            new HttpMethodConstraintElement(null);
        } catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try {
            new ServletSecurityElement(List.of(post, new HttpMethodConstraintElement("POST")));
        } catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        showMethods(new ServletSecurityElement(Defaults.class.getAnnotation(ServletSecurity.class)));
        showMethods(new ServletSecurityElement(ServletConstraintsProbe.class.getAnnotation(ServletSecurity.class)));
    }
}
