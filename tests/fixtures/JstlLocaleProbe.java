package fixture;

import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import jakarta.servlet.jsp.jstl.core.Config;
import jakarta.servlet.jsp.jstl.fmt.LocaleSupport;
import jakarta.servlet.jsp.jstl.fmt.LocalizationContext;
import java.io.IOException;
import java.util.Locale;
import java.util.ResourceBundle;

public final class JstlLocaleProbe extends SimpleTagSupport {
    @Override public void doTag() throws IOException {
        PageContext page = (PageContext) getJspContext();
        JspWriter out = page.getOut();
        out.print(LocaleSupport.getLocalizedMessage(page, "hello", "jstlLocale"));
        out.print(LocaleSupport.getLocalizedMessage(page, "missing", "jstlLocale"));
        out.print(LocaleSupport.getLocalizedMessage(page, "hello", "noSuchBundle"));
        Config.set(page, Config.FMT_LOCALIZATION_CONTEXT, "jstlLocale", PageContext.PAGE_SCOPE);
        out.print(LocaleSupport.getLocalizedMessage(page, "hello"));
        out.print(LocaleSupport.getLocalizedMessage(page, "hello", new Object[]{"page"}));
        Config.set(page, Config.FMT_LOCALIZATION_CONTEXT,
                new LocalizationContext(ResourceBundle.getBundle("jstlLocale"), Locale.US),
                PageContext.PAGE_SCOPE);
        out.print(LocaleSupport.getLocalizedMessage(page, "hello", new Object[]{"context"}));
        out.print(LocaleSupport.getLocalizedMessage(page, "hello", new Object[]{"named"}, "jstlLocale"));
    }
}
