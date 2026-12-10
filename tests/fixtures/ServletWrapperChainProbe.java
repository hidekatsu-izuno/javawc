import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletRequestWrapper;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.ServletResponseWrapper;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.util.function.BooleanSupplier;

@WebServlet(urlPatterns = {"/chain", "/invalid", "/forward", "/target"})
public class ServletWrapperChainProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if ("/target".equals(request.getServletPath())) {
            var wrappedRequest = (ServletRequestWrapper) request;
            var wrappedResponse = (ServletResponseWrapper) response;
            response.getWriter().println(request.getDispatcherType() + ":"
                    + wrappedRequest.isWrapperFor((ServletRequest) request.getAttribute("request")) + ":"
                    + wrappedResponse.isWrapperFor((ServletResponse) request.getAttribute("response")) + ":"
                    + wrappedRequest.isWrapperFor(HttpServletRequest.class) + ":"
                    + wrappedResponse.isWrapperFor(HttpServletResponse.class));
            return;
        }

        var innerRequest = new RequestChain(request);
        var innerResponse = new ResponseChain(response);
        var wrappedRequest = new HttpServletRequestWrapper(innerRequest);
        var wrappedResponse = new HttpServletResponseWrapper(innerResponse);

        if ("/forward".equals(request.getServletPath())) {
            request.setAttribute("request", request);
            request.setAttribute("response", response);
            request.getRequestDispatcher("/target").forward(wrappedRequest, wrappedResponse);
            return;
        }

        if ("/invalid".equals(request.getServletPath())) {
            response.getWriter().println(outcome(() -> wrappedRequest.isWrapperFor(Object.class)) + ":"
                    + outcome(() -> wrappedRequest.isWrapperFor(String.class)) + ":"
                    + outcome(() -> wrappedRequest.isWrapperFor((Class<?>) null)) + ":"
                    + outcome(() -> wrappedResponse.isWrapperFor(Object.class)) + ":"
                    + outcome(() -> wrappedResponse.isWrapperFor(String.class)) + ":"
                    + outcome(() -> wrappedResponse.isWrapperFor((Class<?>) null)));
            return;
        }

        var writer = response.getWriter();
        writer.println("request:" + wrappedRequest.isWrapperFor(innerRequest) + ":"
                + wrappedRequest.isWrapperFor(request) + ":"
                + wrappedRequest.isWrapperFor((ServletRequest) null) + ":"
                + wrappedRequest.isWrapperFor(wrappedRequest) + ":"
                + wrappedRequest.isWrapperFor(innerRequest.alias) + ":"
                + wrappedRequest.isWrapperFor(RequestChain.class) + ":"
                + wrappedRequest.isWrapperFor(HttpServletRequest.class) + ":"
                + wrappedRequest.isWrapperFor(SpecialRequest.class) + ":"
                + innerRequest.objects + ":" + innerRequest.types);
        writer.println("response:" + wrappedResponse.isWrapperFor(innerResponse) + ":"
                + wrappedResponse.isWrapperFor(response) + ":"
                + wrappedResponse.isWrapperFor((ServletResponse) null) + ":"
                + wrappedResponse.isWrapperFor(wrappedResponse) + ":"
                + wrappedResponse.isWrapperFor(innerResponse.alias) + ":"
                + wrappedResponse.isWrapperFor(ResponseChain.class) + ":"
                + wrappedResponse.isWrapperFor(HttpServletResponse.class) + ":"
                + wrappedResponse.isWrapperFor(SpecialResponse.class) + ":"
                + innerResponse.objects + ":" + innerResponse.types);

        var replacementRequest = new SpecialRequest(request);
        var replacementResponse = new SpecialResponse(response);
        wrappedRequest.setRequest(replacementRequest);
        wrappedResponse.setResponse(replacementResponse);
        writer.println("replacement:" + wrappedRequest.isWrapperFor(innerRequest) + ":"
                + wrappedResponse.isWrapperFor(innerResponse) + ":"
                + wrappedRequest.isWrapperFor(replacementRequest) + ":"
                + wrappedResponse.isWrapperFor(replacementResponse) + ":"
                + wrappedRequest.isWrapperFor(SpecialRequest.class) + ":"
                + wrappedResponse.isWrapperFor(SpecialResponse.class));
    }

    private static String outcome(BooleanSupplier check) {
        try {
            return Boolean.toString(check.getAsBoolean());
        } catch (RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    private static class SpecialRequest extends HttpServletRequestWrapper {
        SpecialRequest(HttpServletRequest request) { super(request); }
    }

    private static class SpecialResponse extends HttpServletResponseWrapper {
        SpecialResponse(HttpServletResponse response) { super(response); }
    }

    private static class RequestChain extends HttpServletRequestWrapper {
        final ServletRequest alias;
        int objects;
        int types;

        RequestChain(HttpServletRequest request) {
            super(request);
            alias = new SpecialRequest(request);
        }

        @Override
        public boolean isWrapperFor(ServletRequest target) {
            objects++;
            return target == alias || super.isWrapperFor(target);
        }

        @Override
        public boolean isWrapperFor(Class<?> type) {
            types++;
            return type == SpecialRequest.class || super.isWrapperFor(type);
        }
    }

    private static class ResponseChain extends HttpServletResponseWrapper {
        final ServletResponse alias;
        int objects;
        int types;

        ResponseChain(HttpServletResponse response) {
            super(response);
            alias = new SpecialResponse(response);
        }

        @Override
        public boolean isWrapperFor(ServletResponse target) {
            objects++;
            return target == alias || super.isWrapperFor(target);
        }

        @Override
        public boolean isWrapperFor(Class<?> type) {
            types++;
            return type == SpecialResponse.class || super.isWrapperFor(type);
        }
    }
}
