import React from 'react';
import { TABS } from '../../../../utils/enums';
import SongView from '../Tabs/Songs';
import AlbumView from '../Tabs/Albums';
import ArtistView from '../Tabs/Artists';
import PlaylistView from '../Tabs/Playlists';

const tabComponents = {
  [TABS.SONGS]: SongView,
  [TABS.ALBUMS]: AlbumView,
  [TABS.ARTISTS]: ArtistView,
  [TABS.PLAYLISTS]: PlaylistView,
};

export default React.memo(function TabContent({ 
  activeTab, 
  library, 
  libraryPath, 
  songFilter,
  albumFilter,
  artistFilter,
  playlistFilter,
  onClearSongFilter,
  onClearAlbumFilter,
  onClearArtistFilter,
  onClearPlaylistFilter,
  onDeleteSong,
  onDeleteSongs,
  onEditSong,
  onMoveSongs,
  onDeleteAlbum,
  onEditAlbum,
  onEditAlbumCover,
  onDeleteArtist,
  onEditArtist,
  onEditArtistCover,
}) {
  const Component = tabComponents[activeTab];
  
  if (!Component) {
    return null;
  }

  if (activeTab === TABS.PLAYLISTS) {
    return (
      <Component 
        library={library} 
        libraryPath={libraryPath}
        filter={playlistFilter}
        onClearFilter={onClearPlaylistFilter}
      />
    );
  }

  if (activeTab === TABS.SONGS) {
    return (
      <Component 
        library={library} 
        libraryPath={libraryPath}
        onDeleteSong={onDeleteSong}
        onDeleteSongs={onDeleteSongs}
        onEditSong={onEditSong}
        onMoveSongs={onMoveSongs}
        songFilter={songFilter}
        onClearFilter={onClearSongFilter}
      />
    );
  }

  if (activeTab === TABS.ALBUMS) {
    return (
      <Component 
        library={library} 
        libraryPath={libraryPath} 
        onDeleteAlbum={onDeleteAlbum} 
        onEditAlbum={onEditAlbum}
        onEditCover={onEditAlbumCover}
        filter={albumFilter}
        onClearFilter={onClearAlbumFilter}
      />
    );
  }

  if (activeTab === TABS.ARTISTS) {
    return (
      <Component 
        library={library} 
        libraryPath={libraryPath} 
        onDeleteArtist={onDeleteArtist} 
        onEditArtist={onEditArtist}
        onEditCover={onEditArtistCover}
        filter={artistFilter}
        onClearFilter={onClearArtistFilter}
      />
    );
  }

  return <Component library={library} />;
});
