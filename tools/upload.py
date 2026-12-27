"""Upload a video to your own YouTube channel. Private unless --public.

Setup: enable "YouTube Data API v3" in Google Cloud, create a Desktop OAuth
client, save it as client_secret.json here, then:
    pip install google-api-python-client google-auth-oauthlib
"""
import argparse

from google_auth_oauthlib.flow import InstalledAppFlow
from googleapiclient.discovery import build
from googleapiclient.http import MediaFileUpload

SCOPES = ["https://www.googleapis.com/auth/youtube.upload"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video")
    ap.add_argument("--title", required=True)
    ap.add_argument("--description", default="")
    ap.add_argument("--public", action="store_true")
    ap.add_argument("--kids", action="store_true", help="mark as made for kids")
    args = ap.parse_args()

    creds = InstalledAppFlow.from_client_secrets_file("client_secret.json", SCOPES).run_local_server(port=0)
    body = {
        "snippet": {"title": args.title, "description": args.description, "categoryId": "1"},
        "status": {
            "privacyStatus": "public" if args.public else "private",
            "selfDeclaredMadeForKids": args.kids,
        },
    }
    request = build("youtube", "v3", credentials=creds).videos().insert(
        part="snippet,status", body=body, media_body=MediaFileUpload(args.video, resumable=True)
    )
    response = None
    while response is None:
        _, response = request.next_chunk()
    print("Uploaded: https://youtu.be/" + response["id"])


if __name__ == "__main__":
    main()
