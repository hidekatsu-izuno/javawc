import jakarta.servlet.ServletContext;
import jakarta.servlet.descriptor.JspConfigDescriptor;
import jakarta.servlet.descriptor.JspPropertyGroupDescriptor;
import jakarta.servlet.descriptor.TaglibDescriptor;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collection;

public class ServletJspDescriptorProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        ServletContext context = getServletContext();
        JspConfigDescriptor config = context.getJspConfigDescriptor();
        out.println("shared " + (config == request.getServletContext().getJspConfigDescriptor()));
        Collection<TaglibDescriptor> tags = config.getTaglibs();
        for (TaglibDescriptor tag : tags) {
            out.println(tag.getTaglibURI() + " " + tag.getTaglibLocation());
        }
        tags.clear();
        Collection<JspPropertyGroupDescriptor> groups = config.getJspPropertyGroups();
        for (JspPropertyGroupDescriptor group : groups) {
            Collection<String> patterns = group.getUrlPatterns();
            patterns.clear();
            out.println("patterns " + group.getUrlPatterns());
            out.println("includes " + group.getIncludePreludes() + " " + group.getIncludeCodas());
            out.println("el " + group.getElIgnored() + " " + group.getErrorOnELNotFound());
            out.println("page " + group.getPageEncoding() + " " + group.getScriptingInvalid()
                    + " " + group.getIsXml() + " " + group.getDeferredSyntaxAllowedAsLiteral()
                    + " " + group.getTrimDirectiveWhitespaces());
            out.println("other " + group.getDefaultContentType() + " " + group.getBuffer()
                    + " " + group.getErrorOnUndeclaredNamespace());
        }
        groups.clear();
        out.println("sizes " + config.getTaglibs().size() + " " + config.getJspPropertyGroups().size());
    }
}
