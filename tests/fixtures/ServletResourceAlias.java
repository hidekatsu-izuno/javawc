package probe;

import jakarta.annotation.Resource;
import jakarta.annotation.Resources;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import javax.naming.InitialContext;
import javax.naming.NamingException;

class AliasBase extends HttpServlet {
    @Resource(name="otherTitle", lookup="java:comp/env/title") protected String otherTitle;
}

@WebServlet("/*")
@Resources({
    @Resource(name="fromClass", type=String.class, lookup="java:comp/env/otherTitle"),
    @Resource(name="suffix", type=String.class, lookup="java:comp/env/title")
})
public class ServletResourceAlias extends AliasBase {
    @Resource(lookup="java:comp/env/fromClass") private String byField;
    private String bySetter;

    @Resource(lookup="java:comp/env/suffix")
    private void setURLTitle(String value) { bySetter = value; }

    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try {
            InitialContext ctx = new InitialContext();
            String base = "java:comp/env/probe.ServletResourceAlias/";
            res.getWriter().print(otherTitle + "/" + byField + "/" + bySetter + "/"
                    + ctx.lookup(base + "byField") + "/" + ctx.lookup(base + "URLTitle"));
        } catch (NamingException ex) {
            throw new IOException(ex);
        }
    }
}
