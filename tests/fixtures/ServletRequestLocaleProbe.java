import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collections;
import java.util.Enumeration;
import java.util.Locale;

import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/locale")
public class ServletRequestLocaleProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest original, HttpServletResponse response) throws IOException {
        HttpServletRequest request = original;
        if ("wrapper".equals(original.getQueryString())) {
            request = new HttpServletRequestWrapper(original);
        } else if ("override".equals(original.getQueryString())) {
            request = new HttpServletRequestWrapper(original) {
                @Override
                public Locale getLocale() {
                    return Locale.CANADA_FRENCH;
                }

                @Override
                public Enumeration<Locale> getLocales() {
                    return Collections.enumeration(Collections.singleton(getLocale()));
                }
            };
        }

        response.setContentType("text/plain; charset=UTF-8");
        PrintWriter out = response.getWriter();
        try {
            if ("enumeration".equals(original.getQueryString())) {
                request.getLocales();
            } else {
                request.getLocale();
            }
        } catch (IllegalArgumentException failure) {
            out.println(failure);
        }
        Locale preferred = request.getLocale();
        Enumeration<Locale> all = request.getLocales();
        Enumeration<Locale> copy = request.getLocales();
        Locale first = all.nextElement();
        out.println(preferred == request.getLocale());
        out.println(preferred == first && first == copy.nextElement());
        print(first, out);
        while (all.hasMoreElements()) {
            print(all.nextElement(), out);
        }
    }

    private static void print(Locale locale, PrintWriter out) {
        out.println(locale.getLanguage() + ":" + locale.getScript() + ":" + locale.getCountry()
                + ":" + locale.getVariant() + ":" + locale + ":" + locale.toLanguageTag()
                + ":" + locale.getExtension('x') + ":" + locale.getUnicodeLocaleType("nu")
                + ":" + locale.getExtensionKeys().size() + ":" + locale.getUnicodeLocaleKeys().size()
                + ":" + locale.getUnicodeLocaleAttributes().size());
    }
}
