import jakarta.ws.rs.core.Cookie;
import jakarta.ws.rs.core.NewCookie;
import jakarta.ws.rs.core.Response;
import java.util.Date;

public class RestCookieProbe {
    public static void main(String[] args) {
        Cookie.Builder builder = new Cookie.Builder("sid").value("token").version(1)
                .path("/app").domain("example.org");
        Cookie first = builder.build();
        Cookie changed = builder.value("next").build();
        System.out.println(first.getValue() + ":" + changed.getValue());
        System.out.println(first.equals(new Cookie("sid", "token", "/app", "example.org", 1)) + ":" + first.hashCode());
        Cookie parsed = Cookie.valueOf(first.toString());
        System.out.println(parsed.getName() + ":" + parsed.getValue() + ":" + parsed.getVersion());
        System.out.println(new NewCookie(first).getMaxAge());
        NewCookie.Builder rich = new NewCookie.Builder(first);
        rich.comment("sample").maxAge(120).expiry(new Date(1700000000000L))
                .secure(true).httpOnly(true).sameSite(NewCookie.SameSite.LAX);
        NewCookie cookie = rich.build();
        System.out.println(cookie.getExpiry().getTime() + ":" + cookie.getComment() + ":" + cookie.getMaxAge());
        System.out.println(cookie.isSecure() + ":" + cookie.isHttpOnly() + ":" + cookie.getSameSite());
        System.out.println(cookie.toCookie().equals(first) + ":" + cookie.equals(first));
        System.out.println(NewCookie.SameSite.valueOf("LAX") == NewCookie.SameSite.values()[1]);
        NewCookie raw = NewCookie.valueOf("id=one;Path=/;Max-Age=60;Secure;HttpOnly");
        System.out.println(raw.getValue() + ":" + raw.getPath() + ":" + raw.getMaxAge() + ":" + raw.isSecure() + ":" + raw.isHttpOnly());
        System.out.println(cookie.equals(new NewCookie(first, "sample", 120, cookie.getExpiry(),
                true, true, NewCookie.SameSite.LAX)));
        Response response = Response.ok().cookie(cookie, raw).build();
        System.out.println(response.getCookies().size() + ":" + response.getCookies().get("sid").getValue());
        System.out.println(Response.ok().cookie(raw).cookie((NewCookie[]) null).build().getCookies().size());
        try {
            new Cookie.Builder(null).build();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid");
        }
    }
}
