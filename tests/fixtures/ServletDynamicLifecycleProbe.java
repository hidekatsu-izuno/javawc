import jakarta.servlet.AsyncContext;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.FilterConfig;
import jakarta.servlet.FilterRegistration;
import jakarta.servlet.Registration;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRegistration;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

import java.io.IOException;

public class ServletDynamicLifecycleProbe {
    private static String initialized = "";

    private static ServletRegistration.Dynamic servlet(ServletContext context, String name) {
        return (ServletRegistration.Dynamic) context.getServletRegistration(name);
    }

    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            servlet(context, "first").setLoadOnStartup(0);
            servlet(context, "second").setLoadOnStartup(90);
            servlet(context, "deferred").setLoadOnStartup(-17);

            ServletRegistration.Dynamic async = (ServletRegistration.Dynamic)
                    context.getServletRegistrations().get("async");
            async.addMapping("/async");
            async.setAsyncSupported(true);
            servlet(context, "done").setAsyncSupported(true);
            servlet(context, "blocked-filter").setAsyncSupported(true);
            ServletRegistration.Dynamic blocked = servlet(context, "blocked-servlet");
            blocked.setAsyncSupported(true);
            blocked.setAsyncSupported(false);

            FilterRegistration.Dynamic allow = (FilterRegistration.Dynamic)
                    context.getFilterRegistration("allow");
            allow.setAsyncSupported(true);
            Registration.Dynamic deny = (Registration.Dynamic)
                    context.getFilterRegistrations().get("deny");
            deny.setAsyncSupported(false);
        }
    }

    public static class Gate implements Filter {
        private String name;

        @Override
        public void init(FilterConfig config) {
            name = config.getFilterName();
            if (name.equals("allow")) {
                servlet(config.getServletContext(), "second").setLoadOnStartup(2);
            }
        }

        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            ((HttpServletResponse) response).setHeader("X-Gate", name + ":" + request.isAsyncSupported());
            chain.doFilter(request, response);
        }
    }

    public static class Endpoint extends HttpServlet {
        @Override
        public void init() {
            initialized += getServletName() + ",";
        }

        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
            String name = getServletName();
            if (name.equals("async")) {
                AsyncContext async = request.startAsync();
                async.dispatch("/done");
                return;
            }

            response.setContentType("text/plain;charset=UTF-8");
            if ("late".equals(request.getParameter("check"))) {
                ServletContext context = getServletContext();
                try {
                    servlet(context, "deferred").setLoadOnStartup(10);
                    response.getWriter().print("load=allowed|");
                } catch (IllegalStateException expected) {
                    response.getWriter().print("load=closed|");
                }
                response.getWriter().print("servlet=" + late(servlet(context, "blocked-servlet")) + "|");
                response.getWriter().println("filter=" + late((Registration.Dynamic)
                        context.getFilterRegistration("deny")));
                return;
            }

            String async = String.valueOf(request.isAsyncSupported());
            if (name.startsWith("blocked-")) {
                try {
                    request.startAsync().complete();
                    async += ":started";
                } catch (IllegalStateException expected) {
                    async += ":rejected";
                }
            }
            response.getWriter().println(name + "|" + request.getDispatcherType().name()
                    + "|" + async + "|" + initialized);
        }
    }

    private static String late(Registration.Dynamic registration) {
        try {
            registration.setAsyncSupported(true);
            return "allowed";
        } catch (IllegalStateException expected) {
            return "closed";
        }
    }
}
