package fixture;

import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;

public final class PageAttributeProbe extends SimpleTagSupport {
    private int count;
    private String text;
    public void setCount(int count) {
        this.count = count;
        getJspContext().setAttribute("setterCount", count);
    }
    public void setText(String text) { this.text = text; }
    public void doTag() throws IOException {
        getJspContext().getOut().print("[" + count + ":" + text + "]");
    }
}
