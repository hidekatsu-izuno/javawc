package example;

import jakarta.ws.rs.GET;
import jakarta.ws.rs.Path;
import jakarta.ws.rs.QueryParam;
import java.util.List;

@Path("raw-collection")
public class RawCollection {
    @GET public String read(@QueryParam("name") List names) { return names.toString(); }
}
