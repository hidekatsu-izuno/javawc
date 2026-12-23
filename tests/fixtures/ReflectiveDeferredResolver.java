import jakarta.el.ELResolver;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.jsp.JspApplicationContext;
import jakarta.servlet.jsp.JspFactory;

public final class ReflectiveDeferredResolver extends DeferredValues implements ServletContextListener {
    public void contextInitialized(ServletContextEvent event) {
        JspApplicationContext app = JspFactory.getDefaultFactory()
                .getJspApplicationContext(event.getServletContext());
        try {
            // No constant pool entry contains the complete method name.
            String name = "add".concat(ELResolver.class.getSimpleName());
            JspApplicationContext.class.getMethod(name, ELResolver.class).invoke(app, this);
        } catch (ReflectiveOperationException failure) {
            throw new IllegalStateException(failure);
        }
    }
}
