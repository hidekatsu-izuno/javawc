import jakarta.servlet.jsp.JspWriter;
import java.io.StringWriter;
import javawc.internal.PageWriter;

public class JspBufferProbe {
    static void clear(JspWriter writer, boolean buffer) {
        try {
            if (buffer) writer.clearBuffer();
            else writer.clear();
            System.out.println("cleared");
        } catch (Exception e) {
            System.out.println(e.getClass().getName() + " " + e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        StringWriter sink = new StringWriter();
        JspWriter direct = new PageWriter(0, true, sink);
        clear(direct, false);
        clear(direct, true);
        direct.print("direct");
        clear(direct, false);
        clear(direct, true);
        System.out.println(sink);

        for (boolean auto : new boolean[]{true, false}) {
            sink = new StringWriter();
            JspWriter page = new PageWriter(4, auto, sink);
            page.flush();
            clear(page, false);
            clear(page, true);
            page.write("ab");
            try {
                page.print("12345".toCharArray());
            } catch (java.io.IOException e) {
                System.out.println(e.getMessage());
            }
            System.out.println(page.getRemaining() + "/" + sink);
            page.clearBuffer();
            try {
                page.write("abcdef");
            } catch (java.io.IOException e) {
                System.out.println(e.getMessage());
            }
            System.out.println(page.getRemaining() + "/" + sink);
            page.flush();
            System.out.println(sink);
            page.close();
            page.close();
            clear(page, true);
        }
    }
}
