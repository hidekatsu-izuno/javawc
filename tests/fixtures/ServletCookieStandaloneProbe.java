import jakarta.servlet.http.Cookie;

public final class ServletCookieStandaloneProbe {
    public static void main(String[] arguments) {
        Cookie cookie = new Cookie("session", "abc");
        cookie.setPath("/clinic");
        cookie.setAttribute("SameSite", "Lax");
        Cookie copy = (Cookie) cookie.clone();
        System.out.println(cookie.getName() + "=" + cookie.getValue());
        System.out.println(copy.getPath() + ":" + copy.getAttribute("samesite"));
        System.out.println(cookie.equals(copy) + ":" + (cookie.hashCode() == copy.hashCode()));
        cookie.setAttribute("samesite", null);
        System.out.println(cookie.getAttribute("SameSite") + ":" + cookie.getAttributes().size());
        try {
            new Cookie("bad;name", "x");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
    }
}
