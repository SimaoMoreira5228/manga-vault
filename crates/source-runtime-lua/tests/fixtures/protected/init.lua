function info()
	return { id = "protected", name = "Protected", version = "0.1.0", kind = "novel" }
end

function fetch_chapter(url)
	local response = flaresolverr.get(url, nil)
	return { response.body }
end

function latest(page) end
function trending(page) end
function search(query, page) end
function fetch_work(url) end
