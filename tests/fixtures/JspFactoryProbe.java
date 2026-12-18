import jakarta.servlet.*;
import jakarta.servlet.jsp.*;

public class JspFactoryProbe extends JspFactory {
    private final String version;
    JspFactoryProbe(String version) { this.version = version; }

    public JspEngineInfo getEngineInfo() {
        return new JspEngineInfo() {
            public String getSpecificationVersion() { return version; }
        };
    }
    public PageContext getPageContext(Servlet servlet, ServletRequest req, ServletResponse res,
            String error, boolean needsSession, int size, boolean autoFlush) {
        System.out.println(error + " " + needsSession + " " + size + " " + autoFlush);
        return null;
    }
    public void releasePageContext(PageContext page) { System.out.println(page == null); }
    public JspApplicationContext getJspApplicationContext(ServletContext context) { return null; }

    public static void main(String[] args) {
        System.out.println(JspFactory.getDefaultFactory() == null);
        JspFactory first = new JspFactoryProbe("first");
        JspFactory.setDefaultFactory(first);
        System.out.println(JspFactory.getDefaultFactory() == first);
        JspEngineInfo saved = JspFactory.getDefaultFactory().getEngineInfo();
        JspFactory.setDefaultFactory(new JspFactoryProbe("second"));
        JspFactory current = JspFactory.getDefaultFactory();
        System.out.println(saved.getSpecificationVersion() + " " + current.getEngineInfo().getSpecificationVersion());
        current.releasePageContext(current.getPageContext(null, null, null, "/failure", true, 4096, false));
        System.out.println(current.getJspApplicationContext(null) == null);
        JspFactory.setDefaultFactory(null);
        System.out.println(JspFactory.getDefaultFactory() == null);
    }
}
