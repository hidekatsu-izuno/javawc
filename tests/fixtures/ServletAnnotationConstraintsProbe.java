import jakarta.servlet.HttpMethodConstraintElement;
import jakarta.servlet.ServletSecurityElement;
import jakarta.servlet.annotation.HttpMethodConstraint;
import jakarta.servlet.annotation.ServletSecurity;

// Neither the method constraint nor the result set is allocated by application code.
@ServletSecurity(httpMethodConstraints = @HttpMethodConstraint(value = "PUT", rolesAllowed = "author"))
public class ServletAnnotationConstraintsProbe {
    public static void main(String[] args) {
        var security = new ServletSecurityElement(
                ServletAnnotationConstraintsProbe.class.getAnnotation(ServletSecurity.class));
        System.out.println(security.getMethodNames().contains("PUT"));
        for (HttpMethodConstraintElement method : security.getHttpMethodConstraints()) {
            System.out.println(method.getMethodName() + " " + method.getRolesAllowed()[0]);
        }
    }
}
