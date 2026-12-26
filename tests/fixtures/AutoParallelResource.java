import jakarta.ws.rs.GET;
import jakarta.ws.rs.Path;

@Path("/compute")
public class AutoParallelResource {
    @GET
    public String compute() {
        return AutoParallelServlet.checked();
    }
}
